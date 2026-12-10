require "./spec_helper"

# EVERY OFFERED OVERLOAD, REPLAYED: each element op of the dump written by the encoder with only its required
# arguments, and with every argument it offers set, replays into a tree that shows what the same builder called
# directly in Crystal shows - pixels, drawn text, the widgets' classes and ids - or raises what it raises. Each paint
# op likewise, painted by a widget from a replayed paint list and from direct calls.
#
# The two sides choose their values independently: the encoder by the kind the dump states, the direct call by the
# Crystal type, under the same rule, by the parameter's name and position j (a string "v-<name>", a shortcut
# "Ctrl+K"; 1 + j % 2, 200 + j, 3.0 + 1.25 j, j even; the last enum member; structs and spans by j; two items for an
# Array; a no-op for a Proc or block; one row of one cell for rows). A parameter the dump omits is left
# to its default on both sides - the direct side decides that from the type alone (a union with more than one valued
# member besides nil and a theme reference has none), so a disagreement about what is offered fails here too.
module Overloads
  include CrymbleUI # the owners' restrictions resolve here (a macro called with a receiver expands in its own module)

  COLOR = CrymbleUI::Color.new(200_u8, 0_u8, 100_u8, 255_u8)

  # The encoder's value for parameter number `j` of `kind`: each parameter's differs from its neighbours', so two
  # arguments swapped show
  def self.value(kind : String, name : String, j : Int32, ui : Enc::Ui) : Enc::V
    k = kind.split('~')[0]
    k = k[4..] if k.starts_with?("opt:")
    color = [200_u8, (j * 20 % 256).to_u8, 100_u8, 255_u8] of Enc::V
    case k
    when "str"              then name == "shortcut" ? "Ctrl+K" : name == "hex" ? "#102030" : name == "json_str" ? CrymbleUI::Theme::DARK_JSON : "v-#{name}" # a chord, a colour, a theme
    when "i32"              then 1 + j % 2
    when "u8"               then (200 + j).to_u8
    when "f64"              then 3.0 + 1.25 * j
    when "bool"             then j.even?
    when "span"             then (1 + j).seconds
    when "struct:Color"     then color
    when "struct:Rect"      then [1.5 + j, 2.5, 30.0 + j, 20.0] of Enc::V
    when "struct:Vec2"      then [3.5 + 2 * j, 4.5 + j] of Enc::V
    when "arr:str"          then ["v-#{name}-0", "v-#{name}-1"] of Enc::V
    when "arr:f64"          then [0.25, 0.75] of Enc::V
    when "arr:struct:Color" then [color, color] of Enc::V
    when "set:i32"          then [1, 3] of Enc::V
    when "bytes"            then Bytes[1, 0, 2]
    when "struct:ImageSource" then ["v-#{name}", Bytes[1, 0, 2]] of Enc::V # an image's key and bytes
    when "drag"             then ["v-#{name}", "t", Bytes[9]] of Enc::V
    when "foreign"          then Twins::Answers.gauge(0.5, 1.0) # the specs' foreign side answers a gauge
    when "grid"             then 0                              # the build's first lens: the grid of 3 x 3 below
    when "timer"            then Overloads.timer_app.answer(CrymbleUI::Timer.new(CrymbleUI::Scheduler.new, 0)).to_i32 # a handle the app answered
    else
      if k.starts_with?("enum:")
        Enc.dump.enums[k[5..]].last[1]
      elsif k.starts_with?("cb(")
        ui.handler { }
      elsif k.starts_with?("bind:") # a binding: its place in the build, its value the bare kind's
        ui.bound(k[5..], value(k[5..], name, j, ui))
      elsif k.starts_with?("struct:") # any other struct: its fields by kind
        Enc.dump.structs[k[7..]].map_with_index { |(f, fk), i| value(fk, f, j + i, ui) }.as(Enc::V)
      else
        raise "overloads spec: no value for #{kind}"
      end
    end
  end

  # `direct_call(op, all)`: owner's public def number `op` called with the rule's values - its required arguments,
  # and with `all` every argument that has one; a required one without a value makes the call raise
  macro def_direct(owner, ret, name = direct_call)
    private def {{name}}(op : Int32, all : Bool) : {{ret}}
        {% begin %}
        {% ms = owner.resolve.methods.select { |m| m.visibility == :public } %}
        case {op, all}
        {% for m, op in ms %}
          {% for all in [false, true] %}
            when { {{op}}, {{all}} }
              {% args = [] of String %}
              {% missing = nil %}
              {% for a, j in m.args %}
                {%
                  v = nil
                  if !a.restriction.is_a?(Nop)
                    ms2 = [] of TypeNode
                    t = a.restriction.resolve
                    (t.union? ? t.union_types : [t]).each { |y| (y.union? ? y.union_types : [y]).each { |x| ms2 << x } }
                    ms2 = ms2.reject { |x| x == ::Nil || x == ::CrymbleUI::ThemeColorRef }
                    if ms2.size == 1
                      x = ms2[0]
                      nm = a.name.stringify
                      if x == ::String
                        v = nm == "shortcut" ? "\"Ctrl+K\"" : "\"v-" + nm + "\""
                      elsif x == ::Int32
                        v = "#{1 + j % 2}"
                      elsif x == ::UInt8
                        v = "#{200 + j}_u8"
                      elsif x == ::Float64
                        v = "#{3.0 + 1.25 * j}"
                      elsif x == ::Bool
                        v = "#{j % 2 == 0}"
                      elsif x == ::Time::Span
                        v = "#{1 + j}.seconds"
                      elsif x < ::Enum
                        v = "#{x}.values.last"
                      elsif x == ::CrymbleUI::Color
                        v = "CrymbleUI::Color.new(200_u8, #{j * 20 % 256}_u8, 100_u8, 255_u8)"
                      elsif x == ::CrymbleUI::Rect
                        v = "CrymbleUI::Rect.new(#{1.5 + j}, 2.5, #{30.0 + j}, 20.0)"
                      elsif x == ::CrymbleUI::Vec2
                        v = "CrymbleUI::Vec2.new(#{3.5 + 2 * j}, #{4.5 + j})"
                      elsif x == ::CrymbleUI::ImageSource
                        v = "CrymbleUI::ImageSource.new(\"v-" + nm + "\", Bytes[1, 0, 2])"
                      elsif x == ::CrymbleUIHost::ForeignData
                        v = "Overloads.gauge_data"
                      elsif x == ::CrymbleUIHost::GridLens
                        v = "CrymbleUIHost::GridLens.new(0_u32)"
                      elsif x == ::CrymbleUI::DragData
                        v = "CrymbleUIHost::ForeignDragData.new(\"v-" + nm + "\", \"t\", Bytes[9])"
                      elsif x.name(generic_args: false) == "CrymbleUI::Source"
                        # a binding: a Source of the value the encoder sends for its place (the bind kind's value); an
                        # optional one is left out, as the encoder leaves it (text_input's excludes its `value`: the
                        # binding spec gives it)
                        y = x.type_vars[0]
                        iv = y == ::Bool ? "#{j % 2 == 0}" : y == ::Int32 ? "#{1 + j % 2}" : y == ::String ? "\"v-" + nm + "\"" : nil
                        v = iv && a.default_value.is_a?(Nop) ? "CrymbleUI::Source(#{y}).new(" + iv + ")" : nil
                      elsif x.name(generic_args: false) == "Set" && x.type_vars[0] == ::Int32
                        v = "Set{1, 3}"
                      elsif x.name(generic_args: false) == "Array" && x.type_vars[0] == ::String
                        v = "[\"v-" + nm + "-0\", \"v-" + nm + "-1\"]"
                      elsif x.name(generic_args: false) == "Array" && x.type_vars[0] == ::Float64
                        v = "[0.25, 0.75]"
                      elsif x.name(generic_args: false) == "Array" && x.type_vars[0] == ::CrymbleUI::Color
                        v = "[CrymbleUI::Color.new(200_u8, #{j * 20 % 256}_u8, 100_u8, 255_u8)] * 2"
                      elsif x.name.starts_with?("Proc(") && x.type_vars[1] == ::Nil
                        ins = x.type_vars[0].type_vars
                        if ins.all? { |i| i == ::String || i == ::Int32 || i == ::Float64 || i == ::Bool || i < ::Enum || i == ::CrymbleUI::DragData || i == ::CrymbleUI::Vec2 }
                          v = "->(" + ins.map_with_index { |i, k| "a#{k} : #{i}" }.join(", ") + ") { }"
                        end
                      end
                    end
                  end
                  req = a.default_value.is_a?(Nop)
                  missing = a.name.stringify if req && v == nil
                  args << a.name.stringify + ": " + v if v && (req || all)
                %}
              {% end %}
              {%
                blk = ""
                if m.block_arg && m.block_arg.restriction.is_a?(ProcNotation)
                  br = m.block_arg.restriction
                  if !br.output.is_a?(Nop) && br.output.resolve == ::CrymbleUI::Widget
                    blk = "{ text(\"c\").as(CrymbleUI::Widget) }"
                  elsif !br.output.is_a?(Nop) && br.output.resolve != ::Nil
                    blk = "{ [[text(\"c\").as(CrymbleUI::Widget)]] }"
                  elsif (br.inputs || [] of ASTNode).size > 0
                    blk = "{ |" + br.inputs.map_with_index { |_x, k| "b#{k}" }.join(", ") + "| }"
                  else
                    blk = "{ }"
                  end
                elsif m.block_arg || m.accepts_block?
                  blk = ret.stringify.includes?("Widget") ? "{ }" : "{ fill_rect(CrymbleUI::Rect.new(0.0, 0.0, 200.0, 200.0), Overloads::COLOR) }"
                end
              %}
              {% if missing %}
                raise "overloads spec: no value for {{m.name}}'s {{missing.id}}"
              {% else %}
                {{m.name}}({{args.join(", ").id}}) {{blk.id}}
              {% end %}
          {% end %}
        {% end %}
        else raise "overloads spec: no def #{op}"
        end
      {% end %}
    end
  end

  # The encoder's foreign value, as the direct call takes it
  # The app whose timers a Timer method's receiver names (Calls reads a timer by the handle its app answered)
  class_getter timer_app : CrymbleUIHost::GenApp { CrymbleUIHost::GenApp.new(NoSide.new) }

  def self.gauge_data : CrymbleUIHost::ForeignData
    v = Twins::Answers.gauge(0.5, 1.0).as(Array(Enc::V))
    CrymbleUIHost::ForeignData.new(v[0].as(Int32).to_u32, v[1].as(Bytes))
  end

  # A grid of 3 x 3 "row.col" texts, as a crymbleui adapter (the direct call's) and as the specs' foreign side answers
  # it (the replay's)
  class Grid3
    include CrymbleUI::Widgets::VirtualMatrix::HeaderlessMatrixAdapter

    def row_count : Int32
      3
    end

    def col_count : Int32
      3
    end

    def cell_paint(row : Int32, col : Int32) : CrymbleUI::Widget
      CrymbleUI::Text.new("#{row}.#{col}")
    end
  end

  # The element op `op` called directly: BuilderMethods' def of that number (the first owner), else Host::Builders'
  # (the second), whose custom widgets the specs' foreign side answers
  class Direct < CrymbleUI::App
    include CrymbleUIHost::Builders
    @side = Enc::Foreign(Nil).new(nil) { }

    def initialize(@op : Int32, @all : Bool)
    end

    private def foreign_side : CrymbleUIHost::Foreign
      @side
    end

    @nowhere = CrymbleUIHost::CellSlot.new

    # an unplaced element called directly is made where the replay makes it: in a container that adopts nothing
    private def nowhere : CrymbleUI::Widget
      @nowhere
    end

    private def unplaced_made(w : CrymbleUI::Widget) : Nil
    end

    # a matrix called directly has a Crystal adapter of the grid the replay's foreign side answers
    private def grid_adapter(grid : CrymbleUIHost::GridLens, id : String?) : CrymbleUI::Widgets::VirtualMatrix::MatrixAdapter
      Overloads::Grid3.new
    end

    def build : CrymbleUI::Widget
      return direct_call(@op, @all).as(CrymbleUI::Widget) if Overloads.window_ops.includes?(@op)
      window("w", 320, 240) do
        vstack do
          if @op >= Overloads.builder_ops
            host_call(@op - Overloads.builder_ops, @all)
          elsif Overloads.tab_ops.includes?(@op) # a tab is placed only inside tabs (crymbleui refuses it elsewhere)
            tabs { direct_call(@op, @all) }
          else
            direct_call(@op, @all)
          end
        end
      end
    end

    Overloads.def_direct(::CrymbleUI::DSL::BuilderMethods, CrymbleUI::Widget)
    Overloads.def_direct(::CrymbleUIHost::Builders, CrymbleUI::Widget?, host_call) # nil: a statement
  end

  # BuilderMethods' public defs: the element ops below this are its, the rest Host::Builders'
  BUILDER_OPS = {{ ::CrymbleUI::DSL::BuilderMethods.methods.select { |m| m.visibility == :public }.size }}

  def self.builder_ops : Int32
    BUILDER_OPS
  end

  class_getter window_ops : Array(Int32) { Enc.dump.op("element", "window").map(&.op) }
  class_getter tab_ops : Array(Int32) { Enc.dump.op("element", "tab").map(&.op) }

  # The same op written by the encoder, inside the same window
  def self.encoded(o : Enc::Op, all : Bool) : CrymbleUIHost::GenApp
    f = Enc::Foreign(Nil).new(nil) do |ui, _|
      one = -> do
        args = {} of String => Enc::V
        # a function (fn) is left out, as the direct call leaves it: this foreign side answers none (the hooks spec does);
        # so is user data, which never crosses (the hover spec gives it)
        # so is an optional binding (text_input's excludes its `value`; the binding spec gives it)
        o.params.each_with_index { |p, j| args[p.name] = value(p.kind, p.name, j, ui) if p.kind != "!" && p.kind != "userdata" && !p.kind.includes?("fn(") && !p.kind.starts_with?("opt:bind:") && (p.req || all) }
        action = o.block.starts_with?("cb(") ? ui.handler { } : nil
        cell = -> { ui.el("text", {"content" => "c"} of String => Enc::V); nil }
        ui.write(o, args, action, o.block == "ret:el" ? cell : [[cell] of Enc::V] of Enc::V) { }
      end
      if o.name == "window"
        one.call
      else
        ui.el("window", {"title" => "w", "width" => 320, "height" => 240} of String => Enc::V) do
          ui.el("vstack") { o.name == "tab" ? ui.el("tabs") { one.call } : one.call }
        end
      end
    end
    CrymbleUIHost::GenApp.new(f)
  end

  # What a user sees of an app (or what it raised building), and its widgets' classes and ids
  def self.seen(app : CrymbleUI::App) : {String, Array(CrymbleUI::Color?), Array({String, Float64}), Array(String)}
    log = CrymbleUI::Testing::TestRenderBackend.text_log = [] of {String, Float64}
    d = CrymbleUI::Testing::Driver.new(app, 320, 240)
    CrymbleUI::Testing::TestRenderBackend.text_log = nil
    tree = app.find_all { true }.map { |w| "#{w.class.name}##{w.id}" }
    {"", Arms.pixels(d), log, tree}
  rescue ex
    CrymbleUI::Testing::TestRenderBackend.text_log = nil
    {"raised: #{ex.message}", [] of CrymbleUI::Color?, [] of {String, Float64}, [] of String}
  end

  # A widget painting either a replayed paint list or the direct calls
  class PaintBox < CrymbleUI::Widget
    include CrymbleUI::PrimitiveBuilder
    include CrymbleUI::LeafLayout
    include CrymbleUIHost::PaintReplay

    def initialize(@list : Bytes?, @op : Int32, @all : Bool)
      super(id: "box")
    end

    def perform_measure(constraints : CrymbleUI::BoxConstraints) : CrymbleUI::Size
      constraints.constrain(CrymbleUI::Size.new(120.0, 80.0))
    end

    def to_primitives(bounds : CrymbleUI::Rect) : Array(CrymbleUI::DrawPrimitive)
      primitives do
        if list = @list
          replay_paint_list_of(list)
        else
          direct
        end
      end
    end

    private def direct : Nil
      direct_call(@op, @all)
    end

    Overloads.def_direct(::CrymbleUI::PrimitiveBuilder, Nil)
  end

  class PaintApp < CrymbleUI::App
    def initialize(@list : Bytes?, @op : Int32, @all : Bool)
    end

    def build : CrymbleUI::Widget
      window("p", 160, 120) { widget(PaintBox.new(@list, @op, @all)) }
    end
  end

  # A paint op written by the encoder: its arguments, and for a block of emitters one fill_rect in it
  def self.paint_list(o : Enc::Op, all : Bool) : Bytes
    ui = Enc::Ui.new
    args = {} of String => Enc::V
    o.params.each_with_index { |p, j| args[p.name] = value(p.kind, p.name, j, ui) if p.kind != "!" && (p.req || all) }
    ui.write(o, args, nil, nil) do
      fr = Enc.dump.op("paint", "fill_rect")[0]
      ui.write(fr, {"bounds" => [0.0, 0.0, 200.0, 200.0] of Enc::V, "color" => [200_u8, 0_u8, 100_u8, 255_u8] of Enc::V} of String => Enc::V, nil, nil) { }
    end
    ui.bytes.dup
  end
end

# The specs' foreign side answers the grid of 3 x 3 (Overloads::Grid3) for any lens
class Enc::Foreign(S)
  def grid(lens : UInt32, row : Int32, col : Int32) : Bytes
    row < 0 ? structure : cell(row, col)
  end

  private def structure : Bytes
    w = CrymbleUIHost::Writer.new
    {3, 3}.each { |n| w.i32(n) }
    w.u8(0_u8)
    w.u8(0_u8)
    w.to_slice
  end

  private def cell(row : Int32, col : Int32) : Bytes
    ui = Enc::Ui.new
    ui.w.u32(0_u32) # no actions
    ui.el("text", {"content" => "#{row}.#{col}"} of String => Enc::V)
    ui.bytes.dup
  end
end

describe "every offered element op of the dump" do
  Enc.dump.ops.select { |o| o.set == "element" && o.offered }.each do |o|
    [false, true].each do |all|
      it "#{o.name} (op #{o.op}, #{all ? "every argument set" : "required arguments only"}) shows what the direct call shows" do
        direct = Overloads.seen(Overloads::Direct.new(o.op, all))
        replayed = Overloads.seen(Overloads.encoded(o, all))
        replayed[0].should eq direct[0]
        replayed[3].should eq direct[3]
        replayed[2].should eq direct[2]
        diff = replayed[1].zip?(direct[1]).count { |(a, b)| a != b }
        diff.should eq 0
        direct[0].should eq "" # the direct call itself builds: a value the rule picks is one crymbleui takes
      end
    end
  end
end

describe "every offered paint op of the dump" do
  Enc.dump.ops.select { |o| o.set == "paint" && o.offered }.each do |o|
    [false, true].each do |all|
      it "#{o.name} (op #{o.op}, #{all ? "every argument set" : "required arguments only"}) paints what the direct calls paint" do
        direct = Overloads.seen(Overloads::PaintApp.new(nil, o.op, all))
        replayed = Overloads.seen(Overloads::PaintApp.new(Overloads.paint_list(o, all), o.op, all))
        direct[0].should eq ""
        replayed[0].should eq ""
        replayed[2].should eq direct[2]
        replayed[1].zip?(direct[1]).count { |(a, b)| a != b }.should eq 0
        direct[1].count { |c| c.try(&.r) == 200 }.should be > 0 # it painted something (every color here has red 200)
      end
    end
  end
end

describe "every offered query and method op of the dump" do
  Enc.dump.ops.select { |o| (o.set == "query" || o.set == "method") && o.offered }.each do |o|
    [false, true].each do |all|
      it "#{o.name} (op #{o.op}, #{all ? "every argument set" : "required arguments only"}) answers by its return kind" do
        ui = Enc::Ui.new
        args = {} of String => Enc::V
        o.params.each_with_index { |p, j| args[p.name] = Overloads.value(p.kind, p.name, j, ui) if p.kind != "!" && (p.req || all) }
        ui.write(o, args, nil, nil) { }
        # inside a callback: a query answers only there (a method anywhere; a timer's, of the app that answered it)
        calls = o.params.first?.try(&.kind) == "timer" ? CrymbleUIHost::Calls.new(Overloads.timer_app) : CrymbleUIHost::Calls.new
        r = CrymbleUIHost::Reader.new(CrymbleUIHost::Host.in_callback_of(nil) { calls.call(o.op, ui.bytes) })
        Enc.get(o.ret, r)
        r.done?.should be_true
      end
    end
  end
end

# A foreign side of no build and no events: the app that answers the timers a Timer method's receiver names
class NoSide < CrymbleUIHost::Foreign
  def build_bytes : Bytes
    Bytes.empty
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    false
  end
end
