require "./spec_helper"
require "./support/kinds"

# HOVER (host/docs/dump_format.md, "Hooks", "Handles", "The boundary"): `on_hover_change` is a statement whose block is
# a hook crymbleui keeps as the app's (`App#on_hover_change`) until it is set again; crymbleui calls it on every hover
# derivation - a move of the pointer, a frame after something under a still pointer moved - not only on a change, and
# the foreign side reads `hovered_widget` (a handle call) then; `user_data` is the foreign side's own: an element with
# some closes with the handle slot, so the hovered widget answers the place the build gave it; act 15 hovers a target
# through the real hover path.
private HOOK       = 0xC000_0000_u32
private alias HC = CrymbleUIHost::HandleCalls
private HOOKS_LEFT = CrymbleUIHost::GenApp::HOOKS_LEFT

# A foreign side placing statusbar_demo's shape: buttons A and B with user data (handles 0 and 1), C without, a
# status bar; build g's hover hook is HOOK | g, its on_closed HOOK | (100 + g). Each hook that fires records the
# hovered widget's handle as the handle call answers it then
private class HoverSide < CrymbleUIHost::Foreign
  getter gen = 0
  property hook_in : Array(Int32)? = nil # the builds that set on_hover_change (nil: every build)
  property closed_too = false
  property show_b = true
  property in_composite = false
  property cover = false      # a popup over the whole window, its own button "Cover" on top of A, B and C
  property hook_writes = false # the hook's first fire writes the state: the status bar shows "hovered"
  getter status = "Ready"
  getter fired = [] of {UInt32, {UInt32, UInt32}?}
  getter left = [] of Array(UInt32)
  getter events = [] of UInt32
  property app : CrymbleUIHost::GenApp? = nil
  @ui = Enc::Ui.new

  def build_bytes : Bytes
    @gen += 1
    g = @gen
    ui = @ui = Enc::Ui.new
    ui.el("window", {"title" => "h", "width" => 600, "height" => 400} of String => Enc::V) do
      ui.el("vstack", {"spacing" => 10.0, "padding" => 10.0} of String => Enc::V) do
        ui.el("button", {"label" => "A", "user_data" => "a"} of String => Enc::V, action: ui.handler { })
        ui.el("button", {"label" => "B", "user_data" => "b"} of String => Enc::V, action: ui.handler { }) if @show_b
        ui.el("button", {"label" => "C"} of String => Enc::V, action: ui.handler { })
      end
      ui.el("statusbar", {"text" => @status} of String => Enc::V, handle: true)
      if @cover
        ui.el("popup", {"x" => 0.0, "y" => 0.0, "width" => 600.0, "height" => 400.0} of String => Enc::V) do
          ui.el("button", {"label" => "Cover"} of String => Enc::V, action: ui.handler { })
        end
      end
      ui.el("on_hover_change", action: (HOOK | g).to_i32!) if @hook_in.nil? || @hook_in.not_nil!.includes?(g)
      ui.el("on_closed", action: (HOOK | (100 + g)).to_i32!) if @closed_too
      if @in_composite
        ui.compose("vstack", {"named" => "Guard"} of String => Enc::V) { ui.el("on_hover_change", action: HOOK.to_i32!) }
      end
    end
    ui.bytes
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    @events << slot
    r = CrymbleUIHost::Reader.new(payload)
    if slot == HOOKS_LEFT
      @left << Array(UInt32).new(r.u32.to_i) { r.u32 }
      false
    elsif slot & HOOK == HOOK
      @fired << {slot, hovered}
      # its first fire only: the rebuild's frame derives the hover again
      (@hook_writes && @fired.size == 1).tap { |w| @status = "hovered" if w }
    else
      @ui.handlers[slot].call(r)
      true
    end
  end

  # `hovered_widget` as the foreign side asks it: none, or (generation, index)
  def hovered : {UInt32, UInt32}?
    r = CrymbleUIHost::Reader.new(CrymbleUIHost::Calls.new(@app).call(HC::HOVERED, Bytes.empty))
    r.u8 == 0 ? nil : {r.u32, r.u32}.tap { r.done?.should be_true }
  end
end

private def session(side : HoverSide) : {CrymbleUIHost::Session, CrymbleUIHost::GenApp}
  app = CrymbleUIHost::GenApp.new(side)
  side.app = app
  {CrymbleUIHost::Session.new(app), app}
end

private def center(app : CrymbleUI::App, label : String) : CrymbleUI::Vec2
  app.root.not_nil!.find_all { |w| w.is_a?(CrymbleUI::Button) && w.label == label }.first.viewport_bounds.center
end

# The pointer moved to `at`, as a user's move reports it (App#update_hover), settled
private def move(s : CrymbleUIHost::Session, at : CrymbleUI::Vec2) : Nil
  s.app.update_hover(at)
  s.settle
end

private def hover(s : CrymbleUIHost::Session, target : String) : Nil
  s.act(15, target, Bytes.empty)
end

private def is_button?(app : CrymbleUIHost::GenApp, h : {UInt32, UInt32}) : Bool
  w = CrymbleUIHost::Writer.new
  w.u32(h[0]); w.u32(h[1]); w.u32(Enc.dump.class_of("Button").to_u32)
  CrymbleUIHost::Calls.new(app).call(HC::IS, w.to_slice.dup) == Bytes[1]
end

describe "on_hover_change" do
  it "is in the dump as a statement, its block a hook; user_data is an element's `userdata` argument" do
    dump = CrymbleUIHost::Vocabulary.dump
    dump.lines.select(&.includes?(" on_hover_change ")).should eq [
      "call element #{Enc.dump.op("element", "on_hover_change").first.op} on_hover_change cb() nil",
    ]
    # every builder that takes crymbleui's user_data: button and both text_inputs, never by bytes of its own
    dump.lines.select(&.starts_with?("  arg user_data ")).should eq ["  arg user_data userdata opt nil"] * 3
    dump.lines.select(&.includes?("user_data")).count(&.starts_with?("  omit ")).should eq 0
    dump.lines.should contain "  skip user_data= Hash(Symbol, String) has no value kind" # no handle property
  end

  it "fires on every hover derivation as crymbleui calls it, the hovered widget the handle the build gave it" do
    side = HoverSide.new
    s, app = session(side)
    g = app.generation.to_u32
    side.fired.should be_empty # no pointer yet
    hover(s, "A")
    side.fired.should eq [{HOOK | g, {g, 0_u32}}] # A's user data made it the build's handle 0
    move(s, center(app, "A") + CrymbleUI::Vec2.new(1.0, 0.0))
    side.fired.size.should eq 2 # a move within the same widget fires too ("Always fire", App#update_hover)
    side.fired.last.should eq({HOOK | g, {g, 0_u32}})
    hover(s, "B")
    side.fired.last.should eq({HOOK | g, {g, 1_u32}})
    hover(s, "C")
    c = side.fired.last[1].not_nil!
    {c[0], c[1] > 1, is_button?(app, c)}.should eq({g, true, true}) # entered into the live table as find enters one
    move(s, CrymbleUI::Vec2.new(590.0, 150.0)) # the window's background: a container, no button
    side.fired.size.should eq 5
    is_button?(app, side.fired.last[1].not_nil!).should be_false
    move(s, CrymbleUI::Vec2.new(-5.0, -5.0)) # outside the window: nothing hovered
    side.fired.last.should eq({HOOK | g, nil})
    side.fired.size.should eq 6
    s.close
  end

  it "fires once in the frame after a rebuild under a still pointer, with the new build's widget; not on an advance" do
    side = HoverSide.new
    s, app = session(side)
    hover(s, "A")
    side.fired.clear
    s.act(6, "", Bytes.empty)
    g = app.generation.to_u32
    side.fired.should eq [{HOOK | g, {g, 0_u32}}] # the new build's hook, the new build's A
    s.act(5, "", CrymbleUIHost::Session.f64_bytes(0.5))
    side.fired.size.should eq 1 # nothing moved under the pointer
    s.act(1, "A", Bytes.empty) # a click moves no pointer; its action rebuilds, and that fires once
    side.fired.should eq [{HOOK | g, {g, 0_u32}}, {HOOK | (g + 1), {g + 1, 0_u32}}]
    # the hovered widget removed by a rebuild: once, with what now lies under the pointer (C, moved up)
    hover(s, "B")
    side.fired.clear
    side.show_b = false
    s.act(6, "", Bytes.empty)
    g = app.generation.to_u32
    side.fired.size.should eq 1
    h = side.fired[0][1].not_nil!
    {h[0], h[1] > 1, is_button?(app, h)}.should eq({g, true, true}) # C: no user data, a new place
    # a wheel reports the pointer: once when it reports it elsewhere (A), not again where it was
    s.act(3, "A", CrymbleUIHost::Session.f64_bytes(-1.0))
    side.fired.size.should eq 2
    side.fired.last.should eq({HOOK | g, {g, 0_u32}})
    s.act(3, "A", CrymbleUIHost::Session.f64_bytes(-1.0))
    side.fired.size.should eq 2
    s.close
  end

  it "set by the first build only keeps running after later builds, as in Crystal; nothing is left" do
    side = HoverSide.new.tap(&.hook_in = [1])
    s, app = session(side)
    3.times { s.act(6, "", Bytes.empty) }
    hover(s, "B")
    side.fired.should eq [{HOOK | 1, {app.generation.to_u32, 1_u32}}]
    side.left.should be_empty
    side.events.should_not contain HOOKS_LEFT
    app.live_hooks.should eq 1
    s.close
  end

  it "set again is replaced: each build tells the one it replaced left, one is held, the newest runs" do
    side = HoverSide.new
    s, app = session(side)
    10.times { s.act(6, "", Bytes.empty) }
    g = app.generation
    side.left.should eq (1...g).map { |b| [HOOK | b.to_u32] }
    app.live_hooks.should eq 1
    hover(s, "A")
    side.fired.map(&.[0]).should eq [HOOK | g.to_u32]
    s.close
  end

  it "is a hook of its own beside the app's on_closed: neither replaces the other" do
    side = HoverSide.new.tap(&.closed_too = true)
    s, app = session(side)
    3.times { s.act(6, "", Bytes.empty) }
    g = app.generation.to_u32
    app.live_hooks.should eq 2
    side.left.flatten.sort.should eq ((1_u32...g).map { |b| HOOK | b } + (1_u32...g).map { |b| HOOK | (100_u32 + b) }).sort
    hover(s, "A")
    s.act(11, "", Bytes.empty)
    side.fired.map(&.[0]).should eq [HOOK | g, HOOK | (100_u32 + g)]
    s.close
  end

  it "is refused inside a composite's build, as every statement" do
    expect_raises(CrymbleUIHost::Refusal, /a statement \(on_hover_change\) inside a composite: crymbleui's composite \(a container class's `build`\) has no on_hover_change; write it in the app's build/) do
      CrymbleUIHost::GenApp.new(HoverSide.new.tap(&.in_composite = true)).build
    end
  end
end

describe "hovered_widget (handle call 0x8000_0006)" do
  it "answers none before the pointer is anywhere, takes no arguments, and in build the live (previous) tree's" do
    side = HoverSide.new
    s, app = session(side)
    side.hovered.should be_nil
    expect_raises(CrymbleUIHost::Refusal, /hovered_widget: 1 bytes follow its arguments/) do
      CrymbleUIHost::Calls.new(app).call(HC::HOVERED, Bytes[0])
    end
    hover(s, "A")
    side.hovered.should eq({app.generation.to_u32, 0_u32})
    s.close
  end
end

describe "user_data" do
  it "never crosses by its own slot: a stream that carries it is refused by name" do
    o = Enc.dump.op("element", "button").find! { |x| x.block.starts_with?("cb(") }
    w = CrymbleUIHost::Writer.new
    w.u16(o.op.to_u16)
    w.str("A")
    w.u8(o.slot("user_data").to_u8)
    w.u8(0xFF_u8)
    expect_raises(CrymbleUIHost::Refusal, /user_data crosses as its element's handle slot \(0xFD\), never by its own slot/) do
      CrymbleUIHost::GenApp.new(OneShot.new(w.to_slice.dup)).build
    end
    # whatever follows the slot (a nil tag, too)
    expect_raises(CrymbleUIHost::Refusal, /user_data crosses as its element's handle slot/) do
      CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(Bytes[0]), Hash(Symbol, String)?)
    end
  end

  it "makes its element one of the build's handles: the hovered widget answers the place the build gave it" do
    side = HoverSide.new
    s, app = session(side)
    app.live_handles.should eq 3 # A, B (user data), the status bar (.handle())
    hover(s, "B")
    side.fired.last.should eq({HOOK | app.generation.to_u32, {app.generation.to_u32, 1_u32}})
    app.live_handles.should eq 3 # found again: no new place
    s.close
  end
end

describe "act 15 (hover)" do
  # its refusal for a target in a VirtualMatrix (the grid takes the hover): matrix_spec.cr, "the hover act on a cell"
  it "is refused for a target that does not resolve, and with an argument" do
    side = HoverSide.new
    s, _ = session(side)
    expect_raises(CrymbleUIHost::Refusal, /no widget is "Nope"/) { hover(s, "Nope") }
    expect_raises(CrymbleUIHost::Refusal, /hover: takes no argument/) { s.act(15, "A", Bytes[1]) }
    s.close
  end

  it "is refused for a target whose centre shows another widget, naming it; nothing is hovered" do
    side = HoverSide.new
    side.cover = true
    s, _ = session(side)
    expect_raises(CrymbleUIHost::Refusal, /hover A: its centre [-0-9.]+,[-0-9.]+ shows "Cover" \(/) { hover(s, "A") }
    side.fired.should be_empty
    hover(s, "Cover")
    side.fired.size.should eq 1
    s.close
  end

  it "settles: a hook that wrote the state has rebuilt when the act returns" do
    side = HoverSide.new
    side.hook_writes = true
    s, app = session(side)
    gen = app.generation
    hover(s, "A")
    side.fired.size.should be >= 1
    side.status.should eq "hovered"
    app.generation.should be > gen
    bar = app.root.not_nil!.find_all(&.is_a?(CrymbleUI::StatusBar)).first.as(CrymbleUI::StatusBar)
    bar.text.should eq "hovered"
    s.close
  end
end

# A foreign side answering one fixed stream
private class OneShot < CrymbleUIHost::Foreign
  def initialize(@bytes : Bytes)
  end

  def build_bytes : Bytes
    @bytes
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    false
  end
end
