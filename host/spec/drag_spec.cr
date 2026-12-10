require "./spec_helper"
require "weak_ref"

private alias HC = CrymbleUIHost::HandleCalls
private alias Session = CrymbleUIHost::Session

# The foreign side's state of the widget-drag specs: what its build places, and every drop its on_drop read
class WidgetDragState
  property label = "Item"
  property source = true   # the draggable placed
  property unplaced = true # the unplaced button written (the build's handle 0); else the draggable drags a text
  property texts = 0       # texts with the ids t0.. (finds fill the live table)
  property gen = 0         # the build being written: the foreign side counts its builds, as the Rust runtime does
  # what the draggable's widget drag names instead of (this build, handle 0): a refusal spec's lie
  property lie : Array(Enc::V)? = nil
  property drops = [] of Array(Enc::V)
end

# window > vstack > the unplaced button "Item" (its handle), the draggable "src" carrying it, a zone "zone" that takes
# widgets, a zone "tzone" that takes texts, a text "out", the texts t0..
private def drag_build(ui : Enc::Ui, s : WidgetDragState) : Nil
  s.gen += 1
  ui.el("window", {"title" => "D", "width" => 300, "height" => 300} of String => Enc::V) do
    ui.el("vstack", {"id" => "v"} of String => Enc::V) do
      if s.unplaced
        ui.el("unplaced", value: -> { ui.el("button", {"label" => s.label, "id" => "item"} of String => Enc::V, action: ui.handler { }, handle: true); nil })
      end
      if s.source
        data = s.lie || (s.unplaced ? [s.gen, 0] of Enc::V : ["Note"] of Enc::V)
        ui.el("draggable", {"data" => data, "id" => "src"} of String => Enc::V) do
          ui.el("text", {"content" => "Widget"} of String => Enc::V)
        end
      end
      drops = s.drops
      on_drop = ui.handler { |r| drops << Enc.get("drag", r).as(Array(Enc::V)) }
      ui.el("drop_zone", {"accept_types" => ["widget"] of Enc::V, "on_drop" => on_drop, "id" => "zone"} of String => Enc::V) do
        ui.el("text", {"content" => "Widget Zone"} of String => Enc::V)
      end
      ui.el("drop_zone", {"accept_types" => ["text"] of Enc::V, "on_drop" => on_drop, "id" => "tzone"} of String => Enc::V) do
        ui.el("text", {"content" => "Text Zone"} of String => Enc::V)
      end
      ui.el("text", {"content" => "Elsewhere", "id" => "out"} of String => Enc::V)
      s.texts.times { |i| ui.el("text", {"content" => "x", "id" => "t#{i}"} of String => Enc::V) }
    end
  end
end

private def drag_session(s = WidgetDragState.new) : {CrymbleUIHost::GenApp, Session, WidgetDragState}
  app = CrymbleUIHost::GenApp.new(Enc::Foreign(WidgetDragState).new(s) { |ui, st| drag_build(ui, st) })
  {app, Session.new(app), s}
end

private def args(& : CrymbleUIHost::Writer -> Nil) : Bytes
  w = CrymbleUIHost::Writer.new
  yield w
  w.to_slice.dup
end

# `is(generation, index, class)`: whether the handle is valid and its widget of the class
private def is?(app, gen : Int32, i : Int32, cls : String) : Bool
  CrymbleUIHost::Calls.new(app).call(HC::IS, args { |w| w.u32(gen.to_u32); w.u32(i.to_u32); w.u32(Enc.dump.class_of(cls).to_u32) }) == Bytes[1]
end

# a Button's `text` through handle (`gen`, `i`), or :none
private def text_of(app, gen : Int32, i : Int32) : Enc::V | Symbol
  p = Enc.dump.prop("Button", "text")
  r = CrymbleUIHost::Reader.new(CrymbleUIHost::Calls.new(app).call(HC::GET, args { |w| w.u32(gen.to_u32); w.u32(i.to_u32); w.u32(p.to_u32) }))
  r.u8 == 0 ? :none : r.str
end

private def act(s : Session, code : Int32, target = "", arg = "") : Nil
  s.act(code.to_u32, target, arg.to_slice)
end

private def refused_build(s : WidgetDragState, message : Regex) : Nil
  app = CrymbleUIHost::GenApp.new(Enc::Foreign(WidgetDragState).new(s) { |ui, st| drag_build(ui, st) })
  ex = expect_raises(CrymbleUIHost::Refusal) { app.build }
  ex.message.not_nil!.should match message
end

# An unplaced widget made into `table` with no other reference to it than the table's (no handle, nothing on this
# stack): a weak reference to it, to see whether a collection keeps it
@[NoInline]
private def unplaced_into(table : CrymbleUIHost::HandleTable) : WeakRef(CrymbleUI::Widget)
  w = CrymbleUI::Button.new("Item")
  table.unplaced(w)
  WeakRef(CrymbleUI::Widget).new(w)
end

# Overwrites the stack below the caller, so no stale slot of a returned frame keeps a widget reachable
@[NoInline]
private def scrub_stack(depth = 64) : Int32
  pad = StaticArray(UInt64, 64).new(0_u64)
  depth == 0 ? pad.sum.to_i : scrub_stack(depth - 1) + pad[depth % 64].to_i
end

describe "a drag of a widget instance" do
  it "holds the build's unplaced widgets while its table lives: a collection between the build and the read keeps them" do
    table = CrymbleUIHost::HandleTable.new
    weak = Array.new(8) { unplaced_into(table) } # widgets with no handle: nothing but the table refers to them
    scrub_stack
    GC.collect
    kept = weak.compact_map(&.value)
    kept.size.should eq 8 # an address-only set let them be collected: a later widget at one of their addresses
    kept.all? { |w| table.live?(w) }.should be_true # would then count as live out of every tree
  end

  it "derives `unplaced`: a block whose value is one element, answering the widget it makes" do
    CrymbleUIHost::Vocabulary.dump.should match /\ncall element \d+ unplaced ret:el Widget\n/
  end

  it "makes the unplaced element adopted by no container; its handle is valid while its build is live" do
    app, _s, _st = drag_session
    g = app.generation
    w = app.handle_widget(g.to_u32, 0_u32, Enc.dump.class_of("Button")).not_nil!
    w.parent.should be_nil
    w.in_live_tree?.should be_false
    app.find("item").should be_nil # in no tree
    text_of(app, g, 0).should eq "Item"
    is?(app, g, 0, "Button").should be_true
    is?(app, g, 0, "Widget").should be_true
    is?(app, g, 0, "Text").should be_false
    is?(app, g - 1, 0, "Button").should be_false # an older build's
  end

  it "hands the drop the widget the build made, by the handle that build's `.handle()` answered" do
    app, s, st = drag_session
    g = app.generation
    act(s, 7, "src", "zone")
    st.drops.should eq [[g, 0, "widget", "Item"] of Enc::V]
  end

  it "hands nothing to a zone that refuses the drag" do
    _app, s, st = drag_session
    ex = expect_raises(CrymbleUIHost::Refusal) { act(s, 7, "src", "tzone") }
    ex.message.not_nil!.should match /drag src onto tzone: the drop was refused: .* does not accept \(a widget drag\)/
    st.drops.should be_empty
  end

  it "holds a drag and releases it where the mouse is; released over no drop target, nothing is dropped" do
    app, s, st = drag_session
    act(s, 13, "src", "out")
    app.drag_manager.dragging?.should be_true
    act(s, 14)
    app.drag_manager.dragging?.should be_false
    st.drops.should be_empty
    act(s, 13, "src", "zone")
    act(s, 14)
    st.drops.size.should eq 1
  end

  it "refuses a release without a held drag, and a second hold" do
    _app, s, _st = drag_session
    expect_raises(CrymbleUIHost::Refusal, /release: no drag is held \(hold one first\)/) { act(s, 14) }
    act(s, 13, "src", "out")
    expect_raises(CrymbleUIHost::Refusal, /hold: a drag is held already \(release it first\)/) { act(s, 13, "src", "zone") }
  end

  it "rebuilt during the drag: the drop names the instance the drag took, which no handle of the live build names" do
    app, s, st = drag_session
    act(s, 13, "src", "zone")
    st.label = "Item2"
    act(s, 6)
    g = app.generation
    act(s, 14)
    st.drops.size.should eq 1
    d = st.drops
    gen, index = d.last[0].as(Int32), d.last[1].as(Int32)
    d.last[2..].should eq ["widget", "Item"] of Enc::V # the first build's button, its label
    gen.should eq g
    index.should_not eq 0                           # 0 is that build's own button
    is?(app, gen, index, "Button").should be_false # not valid: not of the live build
    # the drop rebuilt the app: the live build's own button, by its handle
    is?(app, app.generation, 0, "Button").should be_true
    text_of(app, app.generation, 0).should eq "Item2"
  end

  it "ends the drag when a rebuild removes the draggable: nothing is dropped" do
    app, s, st = drag_session
    act(s, 13, "src", "zone")
    st.source = false
    act(s, 6)
    app.drag_manager.dragging?.should be_false
    act(s, 14)
    st.drops.should be_empty
  end

  it "drops the taken instance when a rebuild writes no unplaced widget, by a handle that is not valid" do
    app, s, st = drag_session
    act(s, 13, "src", "zone")
    st.unplaced = false # the draggable drags a text now; the drag holds what it took
    act(s, 6)
    act(s, 14)
    d = st.drops.last
    d[2..].should eq ["widget", "Item"] of Enc::V
    is?(app, d[0].as(Int32), d[1].as(Int32), "Widget").should be_false
  end

  it "keeps the build's unplaced widgets when a live table lets go of those that left the live tree" do
    app, s, st = drag_session(WidgetDragState.new.tap(&.texts = 40))
    g = app.generation
    calls = CrymbleUIHost::Calls.new(app)
    40.times { |i| calls.call(HC::FIND, args { |w| w.str("t#{i}"); w.u32(Enc.dump.class_of("Text").to_u32) }) }
    app.live_handles.should eq 41 # the table looked at 32 (a sweep): it let go of none, the unplaced item lives
    is?(app, g, 0, "Button").should be_true
    act(s, 7, "src", "zone")
    st.drops.last[0..1].should eq [g, 0] of Enc::V
  end

  it "refuses a widget drag naming a handle the build has not made before it, or of another build" do
    refused_build(WidgetDragState.new.tap(&.lie = [1, 1] of Enc::V), /a drag of handle 1: the build made 1 handles before it/)
    refused_build(WidgetDragState.new.tap(&.lie = [7, 0] of Enc::V), /a drag of a widget of build 7, in build 1: it carries a handle of the build being written/)
    st = WidgetDragState.new
    st.unplaced = false
    st.lie = [1, 0] of Enc::V
    refused_build(st, /a drag of handle 0: the build made 0 handles before it/)
  end

  it "refuses a widget drag outside a build's stream (a matrix's cell, a call): no handle names its widget there" do
    ex = expect_raises(CrymbleUIHost::Refusal) do
      CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(Bytes[2, 1, 0, 0, 0, 0, 0, 0, 0]), CrymbleUI::DragData)
    end
    ex.message.not_nil!.should match /a drag of a widget outside a build's stream \(a matrix's cell, a call\)/
  end
end
