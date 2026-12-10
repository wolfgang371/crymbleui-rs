require "./spec_helper"

private alias Driver = CrymbleUI::Testing::Driver
private alias HC = CrymbleUIHost::HandleCalls

# The foreign side's state: what its build writes through its handle
class HandleState
  property label = "B"
  property write = true
  property after_root = false
end

# window > vstack > (button "b", its handle), text "t"; after the root, a write of `enabled` through it, and of its
# `text` when `after_root`
private def handle_build(ui : Enc::Ui, s : HandleState) : Nil
  ui.el("window", {"title" => "H", "width" => 200, "height" => 120} of String => Enc::V) do
    ui.el("vstack") do
      ui.el("button", {"label" => s.label, "id" => "b"} of String => Enc::V, action: ui.handler { }, handle: true)
      ui.el("text", {"content" => "t", "id" => "t"} of String => Enc::V)
    end
  end
  ui.write_prop(0, "Button", "enabled", false) if s.write
  ui.write_prop(0, "Button", "text", "after the root") if s.after_root
end

private def handle_app(s = HandleState.new) : {CrymbleUIHost::GenApp, Driver, Enc::Foreign(HandleState)}
  f = Enc::Foreign(HandleState).new(s) { |ui, st| handle_build(ui, st) }
  app = CrymbleUIHost::GenApp.new(f)
  {app, Driver.new(app, 200, 120), f}
end

private def args(& : CrymbleUIHost::Writer -> Nil) : Bytes
  w = CrymbleUIHost::Writer.new
  yield w
  w.to_slice.dup
end

# `find(id, class)` through the call: the handle (generation, index), or nil
private def find(calls : CrymbleUIHost::Calls, id : String, cls : String) : {UInt32, UInt32}?
  r = CrymbleUIHost::Reader.new(calls.call(HC::FIND, args { |w| w.str(id); w.u32(Enc.dump.class_of(cls).to_u32) }))
  r.u8 == 0 ? nil : {r.u32, r.u32}
end

# `set(generation, index, prop, value)`: whether it wrote
private def set(calls, h : {UInt32, UInt32}, cls : String, prop : String, v : Enc::V) : Bool
  p = Enc.dump.prop(cls, prop)
  ui = Enc::Ui.new
  ui.w.u32(h[0]); ui.w.u32(h[1]); ui.w.u32(p.to_u32)
  ui.put(Enc.dump.props[p][2], v)
  calls.call(HC::SET, ui.bytes.dup) == Bytes[1]
end

# `get(generation, index, prop)`: the value by the getter's kind, or nil
private def get(calls, h : {UInt32, UInt32}, cls : String, prop : String) : Enc::V | Symbol
  p = Enc.dump.prop(cls, prop)
  r = CrymbleUIHost::Reader.new(calls.call(HC::GET, args { |w| w.u32(h[0]); w.u32(h[1]); w.u32(p.to_u32) }))
  r.u8 == 0 ? :none : Enc.get(Enc.dump.props[p][3].not_nil!, r)
end

private def root(calls : CrymbleUIHost::Calls) : {UInt32, UInt32}?
  r = CrymbleUIHost::Reader.new(calls.call(HC::ROOT, Bytes.empty))
  r.u8 == 0 ? nil : {r.u32, r.u32}
end

# `find_all(generation, index, class)`: the places of the receiver's widgets of the class, in crymbleui's order
private def find_all(calls : CrymbleUIHost::Calls, h : {UInt32, UInt32}, cls : String) : Array(UInt32)
  r = CrymbleUIHost::Reader.new(calls.call(HC::FIND_ALL, args { |w| w.u32(h[0]); w.u32(h[1]); w.u32(Enc.dump.class_of(cls).to_u32) }))
  Array.new(r.u32.to_i32) { r.u32 }.tap { r.done?.should be_true }
end

private def refused(bytes : Bytes, message : Regex) : Nil
  f = Enc::Foreign(HandleState).new(HandleState.new) { |ui, s| handle_build(ui, s) }
  f.mangle = ->(_b : Bytes) { bytes }
  ex = expect_raises(CrymbleUIHost::Refusal) { CrymbleUIHost::GenApp.new(f).build }
  ex.message.not_nil!.should match message
end

describe "handles" do
  it "derives the widget classes and their properties from the classes' own setters" do
    d = CrymbleUIHost::Vocabulary.dump
    d.should contain "\nclass Button Widget\n"
    d.should contain "\nclass Widget -\n"
    d.should contain "\nclass TabPage VStack\n"
    d.should contain "\n  prop background_color opt:struct:Color~ThemeColorRef struct:Color\n" # the getter's own kind
    d.should contain "\n  prop enabled bool bool\n"                                             # its getter is `enabled?`
    d.should contain "\n  skip on_click_callback= " # a Proc: no property, and the dump says why
    # a custom widget's data is written by its typed value alone, in a build: its encoded bytes are no property
    d.should contain "\nclass ForeignWidget Widget\n"
    d.should_not match /\nclass ForeignWidget Widget\n(  [^\n]*\n)*  prop data /
    d.should_not match /\nclass Button Widget\n(  prop [^\n]*\n)*  prop enabled /               # Widget's, not Button's
    # the spec's own widget class: a setter added is a property, with nothing listed by hand
    k = KindsSpec::Vocabulary.dump
    k.should contain "\nclass KindsSpecLamp Text\n"
    k.should contain "\n  prop glow i32 i32\n"
    k.should contain "\n  prop hue f64\n"                       # no getter: written, not read
    k.should contain "\n  prop tint opt:struct:Color struct:Color\n"
    k.should contain "\n  prop lit bool bool\n"
    k.should contain "\n  skip on_glow= (Proc(Nil) | Nil) has no value kind\n"
    # a setter of a module the class includes is the class's; an overloaded one is named, with why, and stops nothing
    k.should match /\nclass KindsSpecLamp Text\n(  [^\n]*\n)*  prop dim i32 i32\n/
    k.should contain "\n  skip shade= 2 setters: a property is one setter\n"
  end

  it "keeps the getter above for a setter a subclass overrides" do
    KindsSpec::Vocabulary.dump.should match /\nclass KindsSpecBrightLamp KindsSpecLamp\n(  [^\n]*\n)*  prop glow i32 i32\n/
  end

  it "names a subclass's setter of another type than the one above a skip: the one above stays its handle's" do
    k = KindsSpec::Vocabulary.dump
    k.should match /\nclass KindsSpecBrightLamp KindsSpecLamp\n(  [^\n]*\n)*  skip hue= KindsSpecLamp#hue= takes another type: a property is one setter\n/
    k.should_not match /\nclass KindsSpecBrightLamp KindsSpecLamp\n(  [^\n]*\n)*  prop hue /
    # one above whose type is named in its class only: another type too, as far as the dump can tell
    k.should contain "\n  skip beam= Level names no type outside its class\n"
    k.should match /\nclass KindsSpecBrightLamp KindsSpecLamp\n(  [^\n]*\n)*  skip beam= KindsSpecLamp#beam= takes Level, a type named in its class only: a property is one setter\n/
  end

  it "gives no getter when the nearest def, or a subclass's own, cannot be called from outside" do
    k = KindsSpec::Vocabulary.dump
    # BrightLamp's `ray` is private: neither its handle nor Lamp's reads `ray` (a Lamp may be a BrightLamp)
    k.should match /\nclass KindsSpecBrightLamp KindsSpecLamp\n(  [^\n]*\n)*  prop ray i32\n/
    k.should match /\nclass KindsSpecLamp Text\n(  [^\n]*\n)*  prop ray i32\n/
  end

  it "replays a build's writes after its root, once, into the widgets its handles name" do
    s = HandleState.new
    s.after_root = true
    app, _d, _f = handle_app(s)
    b = app.find("b").as(CrymbleUI::Button)
    b.enabled?.should be_false
    b.text.should eq "after the root"
    app.live_handles.should eq 1
  end

  it "refuses a write through a handle the build has not made, of another class's property, a truncated one" do
    ui = Enc::Ui.new
    ui.el("window", {"title" => "H", "width" => 200, "height" => 120} of String => Enc::V) do
      ui.el("text", {"content" => "t"} of String => Enc::V, handle: true)
    end
    ui.write_prop(1, "Widget", "enabled", false)
    refused(ui.bytes.dup, /a write through handle 1: the build made 1 handles/)
    ui = Enc::Ui.new
    ui.el("window", {"title" => "H", "width" => 200, "height" => 120} of String => Enc::V) do
      ui.el("text", {"content" => "t"} of String => Enc::V, handle: true)
    end
    ui.write_prop(0, "Button", "text", "x")
    refused(ui.bytes.dup, /a write of Button#text= through handle 0, which is not of its class/)
    ui = Enc::Ui.new
    ui.el("window", {"title" => "H", "width" => 200, "height" => 120} of String => Enc::V) do
      ui.el("text", {"content" => "t"} of String => Enc::V, handle: true)
    end
    ui.w.u16(0xFFFF_u16) # the writes follow: one cut short
    ui.w.u16(0)
    refused(ui.bytes.dup, /truncated: u32 needs 4 bytes, 2 left/)
  end

  it "finds a live widget of a class once: the same handle each time, a table that does not grow" do
    app, _d, _f = handle_app
    calls = CrymbleUIHost::Calls.new(app)
    first = find(calls, "b", "Button").not_nil!
    first.should eq({app.generation.to_u32, 0_u32}) # the build's own handle of it
    t = find(calls, "t", "Text").not_nil!
    100.times do
      find(calls, "b", "Button").should eq first
      find(calls, "t", "Widget").should eq t
    end
    app.live_handles.should eq 2
    find(calls, "t", "Button").should be_nil # the class test
    find(calls, "nope", "Widget").should be_nil
  end

  it "writes and reads through a live handle; one of an older generation answers false and none" do
    s = HandleState.new
    s.write = false
    app, d, _f = handle_app(s)
    calls = CrymbleUIHost::Calls.new(app)
    h = find(calls, "b", "Button").not_nil!
    set(calls, h, "Button", "text", "Set").should be_true
    app.find("b").as(CrymbleUI::Button).text.should eq "Set"
    get(calls, h, "Button", "text").should eq "Set"
    get(calls, h, "Widget", "enabled").should eq true
    s.label = "Rebuilt"
    app.request_rebuild
    d.settle
    set(calls, h, "Button", "text", "Stale").should be_false
    get(calls, h, "Button", "text").should eq :none
    app.find("b").as(CrymbleUI::Button).text.should eq "Rebuilt"
    fresh = find(calls, "b", "Button").not_nil!
    fresh[0].should eq h[0] + 1
    get(calls, fresh, "Button", "text").should eq "Rebuilt"
  end

  it "answers false and none for a widget crymbleui disposed while its generation is live (an overlay closed)" do
    app, _d, _f = handle_app
    calls = CrymbleUIHost::Calls.new(app)
    h = find(calls, "t", "Text").not_nil!
    w = app.find("t").not_nil!
    window = app.root.as(CrymbleUI::Window)
    window.add_overlay(w)
    window.remove_overlay(w) # crymbleui's one close of an overlay: it disposes what it shows
    w.dead?.should be_true
    set(calls, h, "Text", "text", "into the dead").should be_false
    get(calls, h, "Text", "text").should eq :none
  end

  it "refuses a property it does not have; answers false and none for an index its table has not, or another class" do
    app, _d, _f = handle_app
    calls = CrymbleUIHost::Calls.new(app)
    gen = app.generation.to_u32
    expect_raises(CrymbleUIHost::Refusal, /no property/) do
      calls.call(HC::GET, args { |w| w.u32(gen); w.u32(0_u32); w.u32(CrymbleUIHost::Props::COUNT) })
    end
    # a handle the foreign side holds from elsewhere: nothing written, the app not poisoned
    set(calls, {gen, 9_u32}, "Widget", "enabled", false).should be_false
    get(calls, {gen, 9_u32}, "Widget", "enabled").should eq :none
    t = find(calls, "t", "Text").not_nil!
    set(calls, t, "Button", "text", "not a button").should be_false
    get(calls, t, "Button", "text").should eq :none
    app.find("t").as(CrymbleUI::Text).text.should eq "t"
    set(calls, t, "Text", "text", "still answers").should be_true
  end

  it "answers the live tree's root, and a widget's widgets of a class in crymbleui's order, itself included, each once" do
    app, _d, _f = handle_app
    calls = CrymbleUIHost::Calls.new(app)
    r = root(calls).not_nil!
    r.should eq({app.generation.to_u32, 1_u32}) # place 0 is the build's own handle of the button
    get(calls, r, "Window", "title").should eq "H"
    texts = find_all(calls, r, "Text")
    texts.size.should eq 1
    texts.should eq [find(calls, "t", "Text").not_nil![1]] # the place find answers
    buttons = find_all(calls, r, "Button")
    buttons.should eq [0_u32] # the build's own handle of it
    all = find_all(calls, r, "Widget")
    all.size.should eq app.root.not_nil!.find_all { true }.size
    all.first.should eq r[1] # the receiver first, as Widget#find_all answers it
    find_all(calls, {r[0], texts[0]}, "Text").should eq texts # itself
    find_all(calls, {r[0], texts[0]}, "Button").should be_empty
    size = app.live_handles
    100.times { find_all(calls, r, "Widget").should eq all }
    root(calls).should eq r
    app.live_handles.should eq size
    app.live_handles.should eq all.size
  end

  it "answers no widgets through an invalid receiver: an older generation's, a place the table has not, a dead one" do
    app, d, _f = handle_app
    calls = CrymbleUIHost::Calls.new(app)
    r = root(calls).not_nil!
    find_all(calls, {r[0], 99_u32}, "Widget").should be_empty
    t = find(calls, "t", "Text").not_nil!
    w = app.find("t").not_nil!
    window = app.root.as(CrymbleUI::Window)
    window.add_overlay(w)
    window.remove_overlay(w)
    find_all(calls, t, "Widget").should be_empty
    app.request_rebuild
    d.settle
    find_all(calls, r, "Widget").should be_empty
    root(calls).not_nil![0].should eq r[0] + 1
    expect_raises(CrymbleUIHost::Refusal, /find_all: no class/) do
      calls.call(HC::FIND_ALL, args { |x| x.u32(r[0] + 1); x.u32(0_u32); x.u32(CrymbleUIHost::Props::PARENT.size.to_u32) })
    end
    expect_raises(CrymbleUIHost::Refusal, /root: 1 bytes follow/) { calls.call(HC::ROOT, Bytes[0]) }
  end

  it "answers no root before a build is live" do
    f = Enc::Foreign(HandleState).new(HandleState.new) { |ui, s| handle_build(ui, s) }
    app = CrymbleUIHost::GenApp.new(f)
    root(CrymbleUIHost::Calls.new(app)).should be_nil
  end

  it "writes and reads a derived property of the spec's own class, and refuses a read without a getter" do
    k = KindsSpec.dump
    lamp = KindsSpec::Lamp.new("l")
    glow = k.prop("KindsSpecLamp", "glow")
    r = CrymbleUIHost::Reader.new(args { |w| w.i32(7) })
    KindsSpec::Props.write(lamp, glow, r).should be_true
    lamp.glow.should eq 7
    o = CrymbleUIHost::Writer.new
    KindsSpec::Props.read(lamp, glow, o).should be_true
    o.to_slice.should eq Bytes[7, 0, 0, 0]
    KindsSpec::Props.write(CrymbleUI::Text.new("t"), glow, CrymbleUIHost::Reader.new(args { |w| w.i32(1) })).should be_false
    expect_raises(CrymbleUIHost::Refusal, /KindsSpecLamp#hue has no getter/) do
      KindsSpec::Props.read(lamp, k.prop("KindsSpecLamp", "hue"), CrymbleUIHost::Writer.new)
    end
  end
end
