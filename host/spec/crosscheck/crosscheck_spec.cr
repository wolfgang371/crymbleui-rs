require "../spec_helper"
require "../twins/small"
require "../twins/handles"

# THE CROSS-CHECK, the Crystal half (tools/crosscheck.sh runs both; the Rust half is
# rust/crymbleui/src/tests/crosscheck.rs). Rust's builds of each case, as files of steps, replayed into crymbleui's
# real builders: the replay shows what the same UI written directly in the DSL shows (pixels AND drawn text) before
# and after every act, the events crymbleui fires are the ones Rust expects (slot and payload, byte for byte), and
# every rebuild Rust made after them replays whole. No boundary code: the files carry what the table will.
DIR = ENV["CRYMBLEUI_CROSSCHECK_DIR"]? || raise "set CRYMBLEUI_CROSSCHECK_DIR (tools/crosscheck.sh does)"

private alias Driver = CrymbleUI::Testing::Driver

# THE ADAPTER'S DEFAULTS: a 10 x 6 adapter that writes none of crymbleui's defs with a body of its own
class DefaultsSample
  include CrymbleUI::Widgets::VirtualMatrix::HeaderlessMatrixAdapter

  def row_count : Int32
    10
  end

  def col_count : Int32
    6
  end

  def cell_paint(row : Int32, col : Int32) : CrymbleUI::Widget
    CrymbleUIHost::CellSlot.new
  end
end

# Rust's side of one case, from its steps: each event checked against the next event step; a build asked for is the
# last Rust made before the next event step (Rust rebuilds after every event; one the host did not ask for, when
# crymbleui fires twice before it rebuilds, is passed over: the state is the same either way)
class Steps < CrymbleUIHost::Foreign
  include Twins::Answering
  # a build's stream, an event Rust expects, or (after its build) the answer of the build's function `slot` to `bytes`
  record Step, build : Bool, slot : UInt32, bytes : Bytes, answer : Bytes? = nil

  getter fired = [] of String
  getter builds = 0
  @steps : Array(Step)
  @answers = {} of {UInt32, Bytes} => Bytes

  def initialize(@name : String)
    @steps = File.read_lines("#{DIR}/#{@name}.steps").map do |l|
      w = l.split(' ')
      case w[0]
      when "build"  then Step.new(true, 0_u32, w[1].hexbytes)
      when "answer" then Step.new(true, w[1].to_u32, w[2].hexbytes, w[3].hexbytes)
      else               Step.new(false, w[1].to_u32, (w[2]? || "").hexbytes)
      end
    end
    @at = 0
    @current = Bytes.empty
  end

  # Rust's build after the events so far (a rebuild with no event between is the same state: the same bytes again),
  # with the answers Rust gave its functions
  def build_bytes : Bytes
    while (s = @steps[@at]?) && s.build
      if a = s.answer
        @answers[{s.slot, s.bytes}] = a
      else
        @current = s.bytes
        @answers.clear
      end
      @at += 1
    end
    @builds += 1
    @current
  end

  # A function of the live build asked: Rust's answer to these arguments
  def answer(slot : UInt32, args : Bytes) : Bytes
    @answers[{slot, args}]? || raise "#{@name}: crymbleui asked function #{slot} with #{args.hexstring.inspect}; Rust " +
                                     "answered it #{@answers.keys.map { |(sl, a)| "#{sl} #{a.hexstring}" }}"
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    while (s = @steps[@at]?) && s.build
      @at += 1
    end
    s = @steps[@at]?
    unless s && !s.build && s.slot == slot && s.bytes == payload
      raise "#{@name}: crymbleui fired slot #{slot} with #{payload.hexstring.inspect}; Rust's step #{@at} is " +
            (s ? (s.build ? "a build" : "slot #{s.slot} with #{s.bytes.hexstring.inspect}") : "none (the steps ended)")
    end
    @fired << "#{slot}:#{payload.hexstring}"
    @at += 1
    # hooks that left, a bound edit: no rebuild
    slot != CrymbleUIHost::GenApp::HOOKS_LEFT && slot & 0xE000_0000_u32 != CrymbleUIHost::GenApp::BOUND
  end

  def done? : Bool
    @at == @steps.size
  end
end

alias Act = {String, Proc(Driver, Nil)}

# Plays `acts` on the twin, then on Rust's replayed builds (each side alone: crymbleui's clock and focus are
# process-wide, so interleaving the two would let one side's act move the other's time), comparing after each
private def cross(name : String, twin : CrymbleUI::App, size : {Int32, Int32}, acts : Array(Act)) : Steps
  steps = Steps.new(name)
  app = CrymbleUIHost::GenApp.new(steps)
  all = [{"start", ->(_d : Driver) { }}] + acts
  seen = [twin, app].map do |a|
    d = nil
    Arms.drawn(d = Driver.new(a, *size)) { }
    all.map do |(what, act)|
      text = Arms.drawn(d.not_nil!) { act.call(d.not_nil!) }
      # every build crymbleui asked for replayed whole (a refused one keeps the generation)
      app.generation.should eq(steps.builds), "#{name}, #{what}: #{steps.builds} builds asked, #{app.generation} replayed" if a == app
      {text, Arms.pixels(d.not_nil!)}
    end
  end
  all.each_with_index do |(what, _), i|
    ta, pa = seen[0][i]
    tb, pb = seen[1][i]
    tb.should eq(ta), "#{name}, #{what}: drawn text: the twin #{ta}, Rust's #{tb}"
    diff = pa.zip(pb).count { |(x, y)| x != y }
    diff.should eq(0), "#{name}, #{what}: #{diff} pixels differ"
  end
  steps.done?.should be_true, "#{name}: every step of Rust's replayed and fired"
  steps
end

private def click(id : String) : Act
  {"click #{id}", ->(d : Driver) { d.click(id) }}
end

# A space typed into the open list's filter, as the sweep's `type text_input " "` (the target clicked first: the keyboard
# is there): a checkable list toggles its highlighted row on it
private def space(d : Driver) : Nil
  CrymbleUIHost::Target.parse("text_input").type(d, " ")
end

describe "the cross-check: Rust's builds replayed into crymbleui" do
  it "is generated from the dump the host derives (the op numbers and slots both sides use)" do
    File.read("#{__DIR__}/../../../rust/crymbleui/vocab.txt").should eq CrymbleUIHost::Vocabulary.dump
  end

  it "the todo app shows what its DSL twin shows around every act (its gauge answered by the Crystal gauge)" do
    cross("todo", Twins::Todo.new, {420, 400}, [click("inc"), click("inc"),
                                                {"type Ann", ->(d : Driver) { d.type("name", "Ann") }},
                                                click("show_done"), click("del_b"),
                                                {"wheel list", ->(d : Driver) { d.wheel("list", -2.0) }},
                                                click("del_a"), click("g")])
  end

  it "kinds: enums, nilables given and absent, a value struct, arrays" do
    cross("kinds", Twins::Kinds.new, {320, 260}, [click("left"), click("left"),
                                                  {"wheel strip", ->(d : Driver) { d.wheel("strip", -2.0) }}])
  end

  it "variants: text_input with on_event, checkbox with a CheckState and a Bool, menu_item without a block" do
    cross("variants", Twins::Variants.new, {320, 220}, [{"type ab", ->(d : Driver) { d.type("entry", "ab") }},
                                                        {"press Enter", ->(d : Driver) { d.press("Enter", on: "entry") }},
                                                        click("tri"), click("tri"), click("flag")])
  end

  it "binds: a bound input, checkbox and combo box, their edits fired at BOUND | place with no rebuild" do
    cross("binds", Twins::Binds.new, {320, 220}, [{"type ab", ->(d : Driver) { d.type("entry", "ab") }},
                                                  click("on"), click("show")])
  end

  it "handles: elements entered into the build's table, the writes through them after the root" do
    cross("handles", Twins::Handles.new.tap(&.paint=(false)), {320, 220}, [click("count_button"), click("count_button")])
  end

  it "picks: a multi-select combo_box's sets (crymbleui's insertion order on the wire), a drag of the app's own type" do
    cross("picks", Twins::Picks.new, {320, 240}, [{"open multi", ->(d : Driver) { CrymbleUIHost::Target.parse("multi").click(d) }},
                                                   {"type a space", ->(d : Driver) { space(d) }},
                                                   {"press Down, type a space", ->(d : Driver) { d.press("Down"); space(d) }},
                                                   {"press Up, type a space", ->(d : Driver) { d.press("Up"); space(d) }},
                                                   {"type a space", ->(d : Driver) { space(d) }},
                                                   {"press Escape, drag file zone", ->(d : Driver) { d.press("Escape"); d.drag("file", onto: "zone") }}])
  end

  it "closes: the window's and a panel's on_closed, their hooks told left; summary answered by Rust's function" do
    steps = cross("closes", Twins::Closes.new, {320, 240}, [
      {"close tools", ->(d : Driver) { d.close_panel("tools") }},
      {"close the window", ->(d : Driver) { d.app.handle_close_request; d.settle }},
    ])
    steps.fired.count(&.starts_with?("#{CrymbleUIHost::GenApp::HOOKS_LEFT}:")).should eq 2
  end

  it "images: an ImageSource with its bytes and a path, the image's place in the layout before and after a rebuild" do
    cross("images", Twins::Images.new, {240, 160}, [click("grow"), click("grow")])
  end

  it "composites: a container subclass of each composable builder, named by its class, its children rebuilt" do
    cross("composites", Twins::Composed.new, {320, 240}, [click("retitle"), click("retitle")])
    # and the tree's names: each composite's segment is its type's, as the subclass's is its class's
    names = [Twins::Composed.new, CrymbleUIHost::GenApp.new(Steps.new("composites"))].map do |a|
      Driver.new(a, 320, 240).find("retitle").parent.not_nil!.find_all { true }.map(&.path_id)
    end
    names[1].should eq names[0]
    names[1].should contain "Window/VStack/Tabbed/TabPage/page two"
  end

  it "calls: every, Timer#cancel and local_time as Rust's generated code writes them, answered and fired here" do
    lines = File.read_lines("#{DIR}/calls.steps").map(&.split(' '))
    lines.map(&.first).should eq %w[build call call call]
    side = Fired.new(lines[0][1].hexbytes)
    session = CrymbleUIHost::Session.new(app = CrymbleUIHost::GenApp.new(side))
    begin
      calls = CrymbleUIHost::Calls.new(app)
      answer = ->(l : Array(String)) do
        CrymbleUIHost::Host.in_callback_of(nil) { calls.call(l[1].to_i, (l[2]? || "").hexbytes).dup }
      end
      # every: answers its timer under a handle of the host's own - the first of the process, 1, which the cancel below
      # names as Rust's code wrote it - and an advance fires its block's slot
      handle = answer.call(lines[1])
      handle.should eq Bytes[1, 0, 0, 0]
      lines[2][2].hexbytes[0, 4].should eq handle
      slot = IO::ByteFormat::LittleEndian.decode(UInt32, lines[1][2].hexbytes[-5, 4])
      session.act(5, "", CrymbleUIHost::Session.f64_bytes(0.4))
      session.act(5, "", CrymbleUIHost::Session.f64_bytes(0.4))
      side.fired.should eq [slot, slot]
      # the cancel of that handle (crymbleui's Timer#cancel on the timer the app keeps): no more fires
      answer.call(lines[2]).should eq Bytes.empty
      session.act(5, "", CrymbleUIHost::Session.f64_bytes(2.0))
      side.fired.size.should eq 2
      # local_time: the held local epoch, 2.8 s on
      CrymbleUIHost::Reader.new(answer.call(lines[3])).str.should eq "12:00:02"
    ensure
      session.close
    end
  end

  it "widgets: an unplaced element and a drag of its handle, each build's own; the drop names it in the live table" do
    builds = File.read_lines("#{DIR}/widgets.steps").map { |l| w = l.split(' '); w[0].should eq "build"; w[1].hexbytes }
    side = InTurn.new(builds)
    session = CrymbleUIHost::Session.new(app = CrymbleUIHost::GenApp.new(side))
    begin
      app.generation.should be > 0 # every build Rust wrote for its turn replayed (its drag names that build's handle)
      app.find("item").should be_nil # placed nowhere
      CrymbleUIHost::Target.parse("src").drag(session, CrymbleUIHost::Target.parse("zone"))
      side.fired.size.should eq 1
      r = CrymbleUIHost::Reader.new(side.fired[0])
      {r.u8, r.u32, r.u32, r.str, r.u8, r.str}.should eq({2, app.generation, 0, "widget", 1, "Item"})
      CrymbleUIHost::Wire.read(r, CrymbleUI::Vec2)
      r.done?.should be_true
    ensure
      session.close
    end
  end

  it "themes: Theme.set and Theme.current as Rust's generated code writes them, answered here; the background Rust answers" do
    lines = File.read_lines("#{DIR}/themes.steps").map(&.split(' '))
    lines.map(&.first).should eq %w[build call call background]
    calls = CrymbleUIHost::Calls.new # outside every callback: as Crystal's, these need none
    answer = ->(l : Array(String)) { calls.call(l[1].to_i, (l[2]? || "").hexbytes).dup }
    begin
      # Theme::set(ThemeName::Dark): crymbleui's dark theme
      answer.call(lines[1]).should eq Bytes.empty
      CrymbleUI::Theme.current_name.should eq :dark
      # Theme::current(): the dark theme, read by the dump's line as the crate reads it
      r = CrymbleUIHost::Reader.new(answer.call(lines[2]))
      got = Enc.get("struct:ThemeData", r)
      r.done?.should be_true
      got.as(Array)[0].should eq "Dark"
    ensure
      CrymbleUI::Theme.set(:light)
    end
    # the background Rust's app answers (Color(0, 40, 0)), as the host reads it
    side = Painted.new(lines[0][1].hexbytes, lines[3][1].hexbytes)
    CrymbleUIHost::GenApp.new(side).app_background_color.should eq CrymbleUI::Color.new(0, 40, 0)
  end

  it "grids: a matrix's structure, a tile of spans, adapter answers as Rust's grid answers the host's own questions; an announcement in that build" do
    lines = File.read_lines("#{DIR}/grids.steps").map(&.split(' '))
    lines.map(&.first).should eq %w[build structure] + ["spans"] * 6 + ["adapter"] * (5 + 2 * 40 * 3) + %w[call]
    side = Gridded.new(lines[0][1].hexbytes, lines[1][1].hexbytes)
    lines[2..-2].each { |l| side.answers[l[1]] = l[2].hexbytes }
    session = CrymbleUIHost::Session.new(app = CrymbleUIHost::GenApp.new(side))
    begin
      session.driver.settle
      m = session.driver.find("grid").as(CrymbleUI::VirtualMatrix)
      m.get_bounding_box({3, 1}).should eq({ {3, 0}, {3, 1} })
      m.get_bounding_box({4, 1}).should eq({ {4, 1}, {4, 1} })
      a = m.adapter.not_nil!
      a.cell_get_name(3, 1).should eq "R3C1"
      a.cell_get_name(4, 1).should eq "4,1" # Rust handed it on to another grid's default: crymbleui's, for this question
      a.cell_get_name(3, 1).should eq "R3C1" # asked again
      a.cell_assign(4, 1, "ab").should eq({6, 1})
      m.get_bounding_box({35, 2}).should eq({ {35, 2}, {35, 2} })
      a.cell_get_drag_bounding_box(3, 1).should eq({ {3, 0}, {3, 1} }) # not written: crymbleui's, from the spans
      # the per-frame four as Rust answered them; the frames of the settle asked them of every cell shown
      a.has_active_highlights?.should be_true
      a.cell_highlight_alpha(3, 1).should eq 31_u8
      a.cell_read(3, 1).should eq "3.1"
      a.start_frame.should be_nil
      side.used.count { |q| q[8, 8] == "07000000" }.should be > 10
      side.unknown.should be_empty
      # each answer Rust wrote is one the host asked, but the drag box's tiles below the first (its none answered once)
      # and the cells no frame showed (read and highlighted)
      unused = side.answers.keys - side.used
      unused.count { |q| q.size == 48 }.should eq 2
      unused.all? { |q| q.size == 48 || q[8, 8].in?("01000000", "07000000") }.should be_true
      calls = CrymbleUIHost::Calls.new(app)
      lines[-1][1].to_u32.should eq CrymbleUIHost::HandleCalls::ANNOUNCE
      args = lines[-1][2].hexbytes
      IO::ByteFormat::LittleEndian.encode(app.generation.to_u32, args[0, 4])
      CrymbleUIHost::Host.in_callback_of(nil) { calls.call(CrymbleUIHost::HandleCalls::ANNOUNCE, args).dup }.should eq Bytes[1]
    ensure
      session.close
    end
  end

  it "the adapter's defaults: each def a grid does not write answers crymbleui's default when the app's code calls it" do
    sample = DefaultsSample.new
    seen = Set(String).new
    {% begin %}
      # every def of crymbleui's adapter with a body of its own - public, no `_`, no property, no announcement, no cell -,
      # the first of a name (HeaderlessMatrixAdapter's before MatrixAdapter's), as the host derives them
      {% all = CrymbleUI::Widgets::VirtualMatrix::HeaderlessMatrixAdapter.methods + CrymbleUI::Widgets::VirtualMatrix::MatrixAdapter.methods %}
      {% once = {} of String => Bool %}
      {% defs = [] of ::NoReturn %}
      {% for m in all %}
        {% n = m.name.stringify %}
        {% unless once[n] %}
          {% once[n] = true %}
          {% if m.visibility == :public && !m.abstract? && !n.starts_with?("_") && !n.ends_with?("=") && !n.ends_with?("!") &&
                  !all.any? { |x| x.name.stringify == n + "=" } &&
                  (m.return_type.is_a?(Nop) || !(m.return_type.resolve <= ::CrymbleUI::Widget)) %}
            {% defs << m %}
          {% end %}
        {% end %}
      {% end %}
      File.read_lines("#{DIR}/defaults.steps").each do |l|
        name, args, value = l.split(' ', 3).map(&.strip)
        seen << name
        a, v = CrymbleUIHost::Reader.new(args.hexbytes), CrymbleUIHost::Reader.new(value.hexbytes)
        case name
        {% for m in defs %}
          when {{m.name.stringify}}
            got = sample.{{m.name}}({% for x in m.args %} CrymbleUIHost::GridValue.read(a, {{x.restriction.resolve}}), {% end %})
            rust = CrymbleUIHost::GridValue.read(v, {{m.return_type.is_a?(Nop) ? Nil : m.return_type.resolve}})
            {a.done?, v.done?}.should eq({true, true})
            {name, args, rust}.should eq({name, args, got})
        {% end %}
        else
          fail "#{name}: no def of crymbleui's adapter with a default"
        end
      end
      # every one, but the one no grid can make (crymbleui measures the widget its cell_paint makes, outside the tree)
      seen.to_a.sort.should eq ({{defs.map(&.name.stringify)}} - ["cell_natural_size"]).sort
    {% end %}
  end

  it "tree: root and find_all as Rust's code writes them, answered here in that build" do
    lines = File.read_lines("#{DIR}/tree.steps").map(&.split(' '))
    lines.map(&.first).should eq %w[build call call]
    session = CrymbleUIHost::Session.new(app = CrymbleUIHost::GenApp.new(Fired.new(lines[0][1].hexbytes)))
    begin
      calls = CrymbleUIHost::Calls.new(app)
      answer = ->(op : String, args : Bytes) do
        CrymbleUIHost::Host.in_callback_of(nil) { calls.call(op.to_u32, args).dup }
      end
      # root: no arguments; the live tree's window, under the live generation
      lines[1][1].to_u32.should eq CrymbleUIHost::HandleCalls::ROOT
      (lines[1][2]? || "").should eq ""
      r = CrymbleUIHost::Reader.new(answer.call(lines[1][1], Bytes.empty))
      r.u8.should eq 1
      r.u32.should eq app.generation
      root = r.u32
      get = CrymbleUIHost::Writer.new
      get.u32(app.generation.to_u32)
      get.u32(root)
      get.u32(Enc.dump.prop("Window", "title").to_u32)
      CrymbleUIHost::Reader.new(answer.call(CrymbleUIHost::HandleCalls::GET.to_s, get.to_slice.dup)).tap(&.u8).str.should eq "Tree"
      # find_all through the build's first handle: Rust's first build (1), its place 0, the class Text; answered in the
      # build the host made live, the text itself at the place its `.handle()` took
      lines[2][1].to_u32.should eq CrymbleUIHost::HandleCalls::FIND_ALL
      args = lines[2][2].hexbytes
      head = CrymbleUIHost::Reader.new(args)
      {head.u32, head.u32, head.u32}.should eq({1, 0, Enc.dump.class_of("Text")})
      IO::ByteFormat::LittleEndian.encode(app.generation.to_u32, args[0, 4])
      all = CrymbleUIHost::Reader.new(answer.call(lines[2][1], args))
      all.u32.should eq 1
      all.u32.should eq 0
      app.find_all(&.is_a?(CrymbleUI::Text)).size.should eq 2 # the text "b" is not below "a"
    ensure
      session.close
    end
  end
end

describe "the cross-check's hover" do
  it "hover: user data as Rust's builds write it - the places Rust took, the hovered widget answered at them" do
    lines = File.read_lines("#{DIR}/hover.steps").map(&.split(' '))
    lines.map(&.first).should eq %w[build places hook call]
    side = Fired.new(lines[0][1].hexbytes)
    session = CrymbleUIHost::Session.new(app = CrymbleUIHost::GenApp.new(side))
    begin
      calls = CrymbleUIHost::Calls.new(app)
      answer = ->(op : UInt32, args : Bytes) { CrymbleUIHost::Host.in_callback_of(nil) { calls.call(op, args).dup } }
      places = lines[1][1..].map(&.to_u32)
      places.should eq [0, 1, 2]
      lines[3][1].to_u32.should eq CrymbleUIHost::HandleCalls::HOVERED
      (lines[3][2]? || "").should eq "" # no arguments
      {"a" => places[0], "b" => places[2]}.each do |id, place|
        side.fired.clear
        session.act(15, id, Bytes.empty)
        side.fired.should eq [lines[2][1].to_u32] # the app's hook, once
        r = CrymbleUIHost::Reader.new(answer.call(CrymbleUIHost::HandleCalls::HOVERED, Bytes.empty))
        {r.u8, r.u32, r.u32}.should eq({1, app.generation, place})
        r.done?.should be_true
      end
      # the text's place between them: the text
      get = CrymbleUIHost::Writer.new
      get.u32(app.generation.to_u32)
      get.u32(places[1])
      get.u32(Enc.dump.prop("Text", "text").to_u32)
      CrymbleUIHost::Reader.new(answer.call(CrymbleUIHost::HandleCalls::GET, get.to_slice.dup)).tap(&.u8).str.should eq "t"
    ensure
      session.close
    end
  end
end

# A foreign side whose builds are Rust's, one a build in turn; it records the payloads fired and asks no rebuild
class InTurn < CrymbleUIHost::Foreign
  getter fired = [] of Bytes

  def initialize(@builds : Array(Bytes))
  end

  def build_bytes : Bytes
    @builds.shift? || raise "widgets: the host asked a build more than Rust wrote"
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    @fired << payload.dup
    false
  end
end

# A foreign side of one build that records the slots fired
class Fired < CrymbleUIHost::Foreign
  getter fired = [] of UInt32

  def initialize(@build : Bytes)
  end

  def build_bytes : Bytes
    @build
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    @fired << slot
    false
  end
end

# A build whose background is the bytes Rust answered
class Painted < Fired
  def initialize(build : Bytes, @background : Bytes)
    super(build)
  end

  def background : Bytes
    @background
  end
end

# A build of one matrix whose grid answers as Rust's did: its structure; spans and adapter defs by the host's question
# (the bytes it writes, keyed by their hex) - Rust answered every tile and each cell's per-frame questions; a question
# Rust did not answer is noted (`unknown`, the spec wants none) and answered as a grid that does not write the def; a
# cell a text
class Gridded < Fired
  getter answers = {} of String => Bytes
  getter used = [] of String
  getter unknown = [] of String

  def initialize(build : Bytes, @structure : Bytes)
    super(build)
  end

  def grid(lens : UInt32, row : Int32, col : Int32) : Bytes
    return @structure if row < 0
    ui = Enc::Ui.new
    ui.w.u32(0)
    ui.el("text", {"content" => "#{row}.#{col}"} of String => Enc::V)
    ui.bytes.dup
  end

  def spans(lens : UInt32, k : UInt32, row : Int32, col : Int32, rows : Int32, cols : Int32) : Bytes
    w = CrymbleUIHost::Writer.new
    CrymbleUIHost::Host.span_question(w, lens, k, row, col, rows, cols)
    known(w.to_slice.hexstring)
  end

  def adapter(lens : UInt32, k : UInt32, args : Bytes) : Bytes
    w = CrymbleUIHost::Writer.new
    CrymbleUIHost::Host.adapter_question(w, lens, k, args)
    known(w.to_slice.hexstring)
  end

  private def known(q : String) : Bytes
    unless a = @answers[q]?
      @unknown << q
      return Bytes[0]
    end
    @used << q unless @used.includes?(q)
    a
  end
end
