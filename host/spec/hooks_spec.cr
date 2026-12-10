require "./spec_helper"
require "./support/kinds"

# A FUNCTION ARGUMENT, STATEMENTS AND THE HOOK SPACE (host/docs/dump_format.md, "The streams", "Hooks"): a Proc
# argument that answers a value (`summary:`) is a function the foreign side answers through its `answer` callback, a
# slot of the build's own; a host builder declared `: Nil` is a statement, which places no widget; a statement's block
# is a hook, kept by crymbleui as long as crymbleui keeps it - the app's until set again, a panel's until its build is
# replaced - and the host tells the foreign side which hooks crymbleui no longer holds (HOOKS_LEFT) when a build goes
# live.
private HOOK      = 0xC000_0000_u32
private VEGGIES   = ["Carrot", "Pea", "Bean", "Kale", "Leek"]
private HOOKS_LEFT = CrymbleUIHost::GenApp::HOOKS_LEFT

# A foreign side whose builds place what its properties say; build g's hooks are HOOK | (10 g + k) (k: 0 the app's,
# 1 the panel's, 2 one in an hstack inside the panel), its summary function the slot 100 g
private class HookSide < CrymbleUIHost::Foreign
  getter gen = 0
  property app_hook_in : Array(Int32)? = nil # the builds that set the app's on_closed (nil: every build)
  property app_hook = false
  property panel_hook = false
  property nested_hook = false
  property summary = false
  # the statements written before the window (Crystal's `App#build` may write `on_closed` before its root); no root
  # after them; a second root
  property statements_before = 0
  property no_root = false
  property two_roots = false
  # the statements written after the window (Crystal's `root = window ..; on_closed {..}; root`), and a button with a
  # handle in the window, written through it after them
  property statements_after = 0
  property write_after = false
  # unplaced elements (Crystal's `item = Button.new(..)` in `App#build`) written before the window and after it, each
  # a button `u<k>` (placed nowhere)
  property unplaced_before = 0
  property unplaced_after = 0
  property statement_in_rows = false
  # a composite (`Guard`, a vstack) whose own build writes on_closed: directly, or inside a panel it places; one that
  # writes none, placed inside the panel `tools`
  property composite_hook : Symbol? = nil
  property composite_in_panel = false
  # the app's on_closed written last in the window's block (after the panel and what is in it)
  property app_hook_last = false
  # what the next answer is instead of the summary's text (a refusal spec)
  property answer_bytes : Bytes? = nil
  # every HOOKS_LEFT's ids; every hook that fired; every function slot asked, with the set it was asked for
  getter left = [] of Array(UInt32)
  getter fired = [] of UInt32
  getter asked = [] of {UInt32, Array(Int32)}
  # the app whose live build each ask found (the specs set it), and that build of each ask
  property app : CrymbleUIHost::GenApp? = nil
  getter asked_live = [] of Int32
  getter events = [] of UInt32
  @ui = Enc::Ui.new

  def self.hook(g : Int32, k : Int32) : UInt32
    HOOK | (10 * g + k).to_u32
  end

  def build_bytes : Bytes
    @gen += 1
    g = @gen
    ui = @ui = Enc::Ui.new
    hook = ->(k : Int32) { HookSide.hook(g, k).to_i32! }
    unplaced = ->(k : Int32) do
      ui.el("unplaced", value: -> { ui.el("button", {"label" => "u", "id" => "u#{k}"} of String => Enc::V, action: ui.handler { }); nil })
    end
    @statements_before.times { |k| ui.el("on_closed", action: hook.call(5 + k)) }
    @unplaced_before.times { |k| unplaced.call(k) }
    return ui.bytes if @no_root
    ui.el("window", {"title" => "h", "width" => 500, "height" => 400} of String => Enc::V) do
      ui.el("on_closed", action: hook.call(0)) if @app_hook && (@app_hook_in.nil? || @app_hook_in.not_nil!.includes?(g))
      ui.el("window_panel", {"title" => "T", "x" => 10.0, "y" => 40.0, "width" => 200.0, "height" => 100.0,
                             "id" => "tools"} of String => Enc::V) do
        ui.el("on_closed", action: hook.call(1)) if @panel_hook
        ui.el("hstack") { ui.el("on_closed", action: hook.call(2)) } if @nested_hook
        ui.el("text", {"content" => "t"} of String => Enc::V)
        ui.compose("vstack", {"named" => "Guard"} of String => Enc::V) { ui.el("text", {"content" => "g"} of String => Enc::V) } if @composite_in_panel
      end
      if where = @composite_hook
        ui.compose("vstack", {"named" => "Guard"} of String => Enc::V) do
          if where == :direct
            ui.el("on_closed", action: hook.call(3))
          else
            ui.el("window_panel", {"title" => "G", "x" => 10.0, "y" => 200.0, "width" => 100.0, "height" => 80.0,
                                   "id" => "guard"} of String => Enc::V) { ui.el("on_closed", action: hook.call(3)) }
          end
          ui.el("text", {"content" => "guarded"} of String => Enc::V)
        end
      end
      ui.el("on_closed", action: hook.call(4)) if @app_hook_last
      ui.el("button", {"label" => "b", "id" => "wb"} of String => Enc::V, action: ui.handler { }, handle: true) if @write_after
      if @summary
        ui.el("combo_box", {"items" => VEGGIES.map(&.as(Enc::V)), "selected" => [1, 3] of Enc::V, "width" => 280.0,
                            "id" => "veg", "summary" => 100 * g} of String => Enc::V, action: ui.handler { |_r| })
      end
      if @statement_in_rows
        ui.el("recursive_grid", value: [[->{ ui.el("on_closed", action: hook.call(0)); nil }.as(Enc::V)] of Enc::V] of Enc::V)
      end
    end
    @statements_after.times { |k| ui.el("on_closed", action: hook.call(7 + k)) }
    @unplaced_after.times { |k| unplaced.call(10 + k) }
    ui.el("window", {"title" => "again", "width" => 100, "height" => 100} of String => Enc::V) { } if @two_roots
    ui.write_prop(0, "Button", "text", "written") if @write_after
    ui.bytes
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    @events << slot
    r = CrymbleUIHost::Reader.new(payload)
    if slot == HOOKS_LEFT
      @left << Array(UInt32).new(r.u32.to_i) { r.u32 }
      false
    elsif slot & HOOK == HOOK
      @fired << slot
      false
    else
      @ui.handlers[slot].call(r)
      true
    end
  end

  def answer(slot : UInt32, args : Bytes) : Bytes
    r = CrymbleUIHost::Reader.new(args)
    set = Array(Int32).new(r.u32.to_i) { r.i32 }
    raise "the summary's arguments: #{r.remaining} bytes after the set" unless r.done?
    @asked << {slot, set}
    @asked_live << (@app.try(&.generation) || 0)
    if b = @answer_bytes
      return b
    end
    w = CrymbleUIHost::Writer.new
    w.str(set.empty? ? "(none)" : "#{set.size} of #{VEGGIES.size}")
    w.to_slice.dup
  end
end

private def session(side : HookSide) : {CrymbleUIHost::Session, CrymbleUIHost::GenApp}
  app = CrymbleUIHost::GenApp.new(side)
  side.app = app
  s = CrymbleUIHost::Session.new(app)
  {s, app}
end

private def rebuild(s : CrymbleUIHost::Session) : Nil
  s.act(6, "", Bytes.empty)
end

describe "a function argument" do
  it "is in the dump as `fn(..)`: summary's Proc(Set(Int32), String), the function's inputs and its answer" do
    lines = CrymbleUIHost::Vocabulary.dump.lines.select(&.starts_with?("  arg summary "))
    lines.size.should eq 2 # both multi-select combo_box overloads
    lines.uniq.should eq ["  arg summary opt:fn(set:i32->str) opt nil"]
  end

  it "is answered by the foreign side: the closed box shows the answer to the selection" do
    side = HookSide.new.tap(&.summary = true)
    s, app = session(side)
    s.text_log.map(&.[0]).any?(&.ends_with?("2 of 5")).should be_true
    side.asked.should_not be_empty
    side.asked.map(&.[1]).uniq.should eq [[1, 3]]
    side.asked.map(&.[0]).uniq.should eq [100_u32 * app.generation]
    s.close
  end

  it "of an older build is never asked across rebuilds with the popup open (crymbleui carries no summary)" do
    side = HookSide.new.tap(&.summary = true)
    s, app = session(side)
    CrymbleUIHost::Target.parse("veg").click(s)
    s.tree.lines.count(&.includes?("listboxitem")).should be > 0
    side.asked.clear
    side.asked_live.clear
    3.times { rebuild(s) }
    s.act(5, "", CrymbleUIHost::Session.f64_bytes(0.5))
    side.asked.size.should be > 0
    # every ask the live build's function (an older one asked raises: `answer_slot`)
    side.asked.map(&.[0]).should eq side.asked_live.map { |g| 100_u32 * g }
    side.asked_live.uniq.size.should eq 3
    s.close
  end

  it "of an older build is refused, and an answer that does not decode as its kind is refused" do
    side = HookSide.new.tap(&.summary = true)
    s, app = session(side)
    g = app.generation
    rebuild(s)
    expect_raises(CrymbleUIHost::Refusal, /a function of build #{g} asked while build #{g + 1} is live/) do
      app.answer_slot(g, 100_u32 * g, String, Set{1})
    end
    app.answer_slot(g + 1, 100_u32 * (g + 1), String, Set{1}).should eq "1 of 5"
    side.answer_bytes = Bytes[9, 0, 0, 0, 65] # a length past the end
    expect_raises(CrymbleUIHost::Refusal, /the answer of function slot #{100 * (g + 1)}: truncated/) do
      app.answer_slot(g + 1, 100_u32 * (g + 1), String, Set{1})
    end
    side.answer_bytes = Bytes[1, 0, 0, 0, 65, 7] # a byte after the value
    expect_raises(CrymbleUIHost::Refusal, /the answer of function slot #{100 * (g + 1)}: 1 bytes follow it/) do
      app.answer_slot(g + 1, 100_u32 * (g + 1), String, Set{1})
    end
    side.answer_bytes = Bytes[2, 0, 0, 0, 0xC3, 0x28] # no UTF-8: the check refuses what a read alone would take
    expect_raises(CrymbleUIHost::Refusal, /the answer of function slot #{100 * (g + 1)}: a string is not UTF-8/) do
      app.answer_slot(g + 1, 100_u32 * (g + 1), String, Set{1})
    end
    s.close
  end
end

describe "a statement" do
  it "is in the dump as an element answering nil: on_closed, its block a hook" do
    CrymbleUIHost::Vocabulary.dump.lines.select(&.includes?(" on_closed ")).should eq [
      "call element #{Enc.dump.op("element", "on_closed").first.op} on_closed cb() nil",
    ]
  end

  it "places no widget, and is refused as the build's root and as a value that must be a widget" do
    side = HookSide.new.tap(&.app_hook = true)
    s, _ = session(side)
    s.tree.lines.none?(&.includes?("on_closed")).should be_true
    s.close
    expect_raises(CrymbleUIHost::Refusal, /statements and unplaced elements, then no root element: a build needs a root; an unplaced element is none/) do
      CrymbleUIHost::GenApp.new(HookSide.new.tap { |x| x.statements_before = 1; x.no_root = true }).build
    end
    expect_raises(CrymbleUIHost::Refusal, /a statement \(on_closed\) where a widget is: it places none/) do
      CrymbleUIHost::GenApp.new(HookSide.new.tap(&.statement_in_rows = true)).build
    end
  end

  it "before the root is the app's, as Crystal's App#build may write on_closed before its window; one root still" do
    side = HookSide.new.tap(&.statements_before = 1)
    s, app = session(side)
    s.tree.lines.first.should eq %(window 500x400 "h" quits 0)
    s.act(11, "", Bytes.empty)
    side.fired.should eq [HookSide.hook(app.generation, 5)]
    s.tree.lines.first.should eq %(window 500x400 "h" quits 0) # it ran instead of the quit
    s.close
    # two before it: the newest set is the app's, the one it replaced is left at once (crymbleui's rule)
    side = HookSide.new.tap(&.statements_before = 2)
    s, app = session(side)
    side.left.last.should eq [HookSide.hook(app.generation - 1, 6), HookSide.hook(app.generation, 5)]
    s.act(11, "", Bytes.empty)
    side.fired.should eq [HookSide.hook(app.generation, 6)]
    s.close
    expect_raises(CrymbleUIHost::Refusal, /a second root element \(window\) after the build's root: a build has one root, statements may follow it/) do
      CrymbleUIHost::GenApp.new(HookSide.new.tap { |x| x.statements_before = 1; x.two_roots = true }).build
    end
  end

  it "after the root is the app's too, as Crystal's `root = window ..; on_closed {..}; root`: the last written runs" do
    side = HookSide.new.tap { |x| x.app_hook = true; x.statements_after = 2; x.write_after = true }
    s, app = session(side)
    s.tree.lines.first.should eq %(window 500x400 "h" quits 0)
    s.driver.text("wb").should eq "written" # the writes through the build's handles follow the statements
    s.act(11, "", Bytes.empty)
    side.fired.should eq [HookSide.hook(app.generation, 8)]
    s.tree.lines.first.should eq %(window 500x400 "h" quits 0) # it ran instead of the quit
    s.close
    # one root still: a second after a statement after the first is refused by name; statements alone, by name
    expect_raises(CrymbleUIHost::Refusal, /a second root element \(window\) after the build's root: a build has one root, statements may follow it/) do
      CrymbleUIHost::GenApp.new(HookSide.new.tap { |x| x.statements_after = 1; x.two_roots = true }).build
    end
    expect_raises(CrymbleUIHost::Refusal, /statements and unplaced elements, then no root element: a build needs a root; an unplaced element is none/) do
      CrymbleUIHost::GenApp.new(HookSide.new.tap { |x| x.statements_before = 2; x.no_root = true }).build
    end
  end
end

describe "an unplaced element at the build's level" do
  it "places nothing before the root and after it, as Crystal's `item = Button.new(..)` in App#build: the window stays the root" do
    [{1, 0}, {0, 1}, {2, 2}].each do |before, after|
      side = HookSide.new.tap { |x| x.statements_before = 1; x.unplaced_before = before; x.unplaced_after = after; x.statements_after = 1 }
      s, _ = session(side)
      s.tree.lines.first.should eq %(window 500x400 "h" quits 0)
      s.tree.lines.none?(&.includes?("/u")).should be_true
      s.close
    end
  end

  it "is no root: a build of unplaced elements only is refused by name (Crystal answers the last one as its root)" do
    expect_raises(CrymbleUIHost::Refusal, /statements and unplaced elements, then no root element: a build needs a root; an unplaced element is none/) do
      CrymbleUIHost::GenApp.new(HookSide.new.tap { |x| x.unplaced_before = 1; x.no_root = true }).build
    end
  end
end

describe "a statement inside a composite" do
  it "is refused by name: crymbleui's composite (a container class's build) has no on_closed, directly or in a panel" do
    {:direct, :panel}.each do |where|
      expect_raises(CrymbleUIHost::Refusal, /a statement \(on_closed\) inside a composite: crymbleui's composite \(a container class's `build`\) has no on_closed; write it in the app's build/) do
        CrymbleUIHost::GenApp.new(HookSide.new.tap(&.composite_hook = where)).build
      end
    end
  end

  it "is not one the app writes beside it: a panel's own on_closed with a composite inside the panel stays the panel's" do
    side = HookSide.new.tap { |x| x.panel_hook = true; x.composite_in_panel = true; x.app_hook_last = true }
    s, app = session(side)
    s.tree.lines.should contain "Window/tools/tools_content/Guard/g"
    s.act(12, "tools", Bytes.empty)
    side.fired.should eq [HookSide.hook(app.generation, 1)]
    s.act(11, "", Bytes.empty)
    side.fired.should eq [HookSide.hook(app.generation, 1), HookSide.hook(app.generation, 4)]
    s.close
  end
end

describe "the app's on_closed (a hook crymbleui keeps until it is set again)" do
  it "set by the first build only still runs at the window's close after later builds, as in Crystal, and does not quit" do
    side = HookSide.new.tap { |x| x.app_hook = true; x.app_hook_in = [1] }
    s, app = session(side)
    3.times { rebuild(s) }
    app.generation.should be > 3
    s.act(11, "", Bytes.empty)
    side.fired.should eq [HookSide.hook(1, 0)]
    s.tree.lines.first.should eq %(window 500x400 "h" quits 0)
    side.left.should be_empty # crymbleui holds it still: nothing left
    side.events.should_not contain HOOKS_LEFT
    s.close
  end

  it "set again is replaced: the build that replaced it tells its slot left, and the close runs the newest" do
    side = HookSide.new.tap(&.app_hook = true)
    s, app = session(side)
    10.times { rebuild(s) }
    g = app.generation
    side.left.should eq (1...g).map { |b| [HookSide.hook(b, 0)] }
    app.live_hooks.should eq 1
    s.act(11, "", Bytes.empty)
    side.fired.should eq [HookSide.hook(g, 0)]
    s.close
  end

  it "is the app's in an hstack inside a panel: only the DIRECT container decides, crymbleui's own rule" do
    side = HookSide.new.tap(&.nested_hook = true)
    s, app = session(side)
    s.act(11, "", Bytes.empty)
    side.fired.should eq [HookSide.hook(app.generation, 2)]
    s.act(12, "tools", Bytes.empty)
    side.fired.size.should eq 1 # the panel has no block: it closed itself
    s.close
  end
end

describe "a panel's on_closed (a hook its panel keeps, until its build is replaced)" do
  it "runs at the panel's close instead of closing it, and is left when the next build goes live" do
    side = HookSide.new.tap(&.panel_hook = true)
    s, app = session(side)
    g = app.generation
    s.act(12, "tools", Bytes.empty)
    side.fired.should eq [HookSide.hook(g, 1)]
    s.driver.find("tools").as(CrymbleUI::WindowPanel).closed.should be_false
    side.left.clear
    10.times { rebuild(s) }
    side.left.should eq (g...app.generation).map { |b| [HookSide.hook(b, 1)] }
    app.live_hooks.should eq 1
    s.act(11, "", Bytes.empty) # the window's close: no app hook, so it quits
    s.tree.lines.first.should eq %(window 500x400 "h" quits 1)
    side.fired.size.should eq 1
    s.close
  end

  it "set by an earlier build only runs no more once that build is replaced (crymbleui carries none)" do
    side = HookSide.new.tap(&.panel_hook = true)
    s, app = session(side)
    side.panel_hook = false
    rebuild(s)
    side.left.last.should eq [HookSide.hook(app.generation - 1, 1)]
    s.act(12, "tools", Bytes.empty)
    side.fired.should be_empty
    s.close
  end

  it "costs an app without statements no event: no HOOKS_LEFT across rebuilds" do
    side = HookSide.new.tap(&.summary = true)
    s, app = session(side)
    5.times { rebuild(s) }
    side.events.should_not contain HOOKS_LEFT
    app.live_hooks.should eq 0
    s.close
  end
end

# A foreign side writing the spec's own statement `on_stash` in its first build only: crymbleui (here the spec's
# builder) keeps its block in a class property, where the host does not look
private class StashSide < CrymbleUIHost::Foreign
  getter left = [] of Array(UInt32)
  getter fired = [] of UInt32
  @gen = 0

  def build_bytes : Bytes
    @gen += 1
    g = @gen
    ui = Enc::Ui.new
    ui.using(KindsSpec.dump) do
      ui.el("frame") do
        ui.el("on_stash", action: HOOK.to_i32!) if g == 1
        ui.el("cell", {"label" => "c"} of String => Enc::V)
      end
    end
    ui.bytes
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    r = CrymbleUIHost::Reader.new(payload)
    if slot == HOOKS_LEFT
      @left << Array(UInt32).new(r.u32.to_i) { r.u32 }
    else
      @fired << slot
    end
    false
  end
end

describe "a hook crymbleui keeps where the host does not look" do
  it "is refused when it runs after the host let it go, naming the hook and where the host looks" do
    side = StashSide.new
    app = KindsSpec::App.new(side)
    d = CrymbleUI::Testing::Driver.new(app, 300, 200)
    app.request_rebuild
    d.settle
    side.left.should eq [[HOOK]] # filed as its build's widgets', left with that build
    expect_raises(CrymbleUIHost::Refusal, /crymbleui ran hook 0xc0000000 \(on_stash\), which the host let go: crymbleui keeps that statement's block where the host does not look .*GenApp#app_field_holding/) do
      KindsSpec.stash.not_nil!.call
    end
    side.fired.should be_empty
  end
end
