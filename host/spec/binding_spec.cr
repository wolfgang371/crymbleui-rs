require "./spec_helper"

# TWO-WAY BINDING (host/docs/dump_format.md, "Bindings"): crymbleui's `bind:` parameters (`Source(T)`) are the kind
# `bind:<k>`, a u32 on the wire - the binding's place in the build; the build's values follow its root and statements
# (u16 0xFFFE, their count, the values). The host keeps one Source per binding across builds, by its key - the id of
# the innermost container with an id where the build first places it, the element's own id, its ordinal among the
# build's bindings of that container, own id and type, and its type - writes the build's value into it without
# telling, and tells the foreign side every changed write a widget (or anything else) makes, at the event slot
# `BOUND | place`, its payload the value.
private alias Driver = CrymbleUI::Testing::Driver
private BOUND = CrymbleUIHost::GenApp::BOUND

private class BindState
  property name = ""
  property checked = false
  property pick = 1
  property bound = true
  property twice = false
  property form_id : String? = "form"
  property rows = [] of String
  property row_kind = "str"
  property values = {} of String => Enc::V
  property write_after_root = false
  # the name, done and pick elements with their ids; the rows as bare inputs right in the form (with ids in-<key>)
  property ids = true
  property flat = false
  property flat_ids = true
end

# A foreign side placing window > vstack(id form) > a bound text input (and a second on the same binding), a bound
# checkbox, a bound combo box, then one hstack per row (id row-<key>) with a bound input of the row's own value. It
# records each binding event: (slot, value), and the kinds of its last build's places
private class BindSide < CrymbleUIHost::Foreign
  getter state = BindState.new
  getter events = [] of {UInt32, String}
  getter builds = 0
  @kinds = [] of String
  # what each place of the last build writes into the state (the Rust runtime's lens)
  @writers = [] of Proc(Enc::V, Nil)
  @ui = Enc::Ui.new

  def build_bytes : Bytes
    @builds += 1
    s = @state
    @writers.clear
    ui = @ui = Enc::Ui.new
    ui.el("window", {"title" => "b", "width" => 400, "height" => 400} of String => Enc::V) do
      args = {"spacing" => 4.0} of String => Enc::V
      s.form_id.try { |id| args["id"] = id }
      ui.el("vstack", args) do
        id = ->(args : Hash(String, Enc::V), name : String) { args["id"] = name if s.ids; args }
        if s.bound
          p = ui.bound("str", s.name)
          @writers << ->(v : Enc::V) { s.name = v.as(String); nil }
          ui.el("text_input", id.call({"bind" => p} of String => Enc::V, "name"), handle: s.write_after_root)
          ui.el("text_input", {"bind" => p, "id" => "name2"} of String => Enc::V) if s.twice
        else
          ui.el("text_input", id.call({"value" => s.name} of String => Enc::V, "name"))
        end
        c = ui.bound("bool", s.checked)
        @writers << ->(v : Enc::V) { s.checked = v.as(Bool); nil }
        ui.el("checkbox", id.call({"label" => "Done", "bind" => c} of String => Enc::V, "done"))
        k = ui.bound("i32", s.pick)
        @writers << ->(v : Enc::V) { s.pick = v.as(Int32); nil }
        ui.el("combo_box", id.call({"items" => ["a", "b", "c"] of Enc::V, "bind" => k} of String => Enc::V, "pick"))
        s.rows.each do |r|
          next unless s.flat
          q = ui.bound("str", s.values[r]? || "v#{r}")
          @writers << ->(x : Enc::V) { s.values[r] = x; nil }
          args = {"bind" => q, "width" => 60.0} of String => Enc::V
          args["id"] = "in-#{r}" if s.flat_ids
          ui.el("text_input", args)
        end
        s.rows.each do |r|
          next if s.flat
          ui.el("hstack", {"id" => "row-#{r}"} of String => Enc::V) do
            v = s.values[r]? || (s.row_kind == "bool" ? false : "v#{r}")
            q = ui.bound(s.row_kind, v)
            @writers << ->(x : Enc::V) { s.values[r] = x; nil }
            if s.row_kind == "bool"
              ui.el("checkbox", {"label" => r, "bind" => q} of String => Enc::V)
            else
              ui.el("text_input", {"bind" => q, "width" => 60.0} of String => Enc::V)
            end
          end
        end
      end
    end
    ui.write_prop(0, "TextInput", "value", "written after the root") if s.write_after_root
    @kinds = ui.bind_kinds.dup
    ui.bytes
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    r = CrymbleUIHost::Reader.new(payload)
    if slot & 0xE000_0000_u32 == BOUND
      v = Enc.get(@kinds[slot & ~BOUND], r)
      @events << {slot, v.to_s}
      @writers[slot & ~BOUND].call(v)
      r.done?.should be_true
      return false
    end
    @ui.handlers[slot].call(r)
    true
  end
end

private def bind_app(side = BindSide.new) : {CrymbleUIHost::GenApp, Driver, BindSide}
  app = CrymbleUIHost::GenApp.new(side)
  {app, Driver.new(app, 400, 400), side}
end

private def input(app, id : String) : CrymbleUI::TextInput
  app.root.not_nil!.find_all { |w| w.id == id }.first.as(CrymbleUI::TextInput)
end

private def rebuild(app, d) : Nil
  app.request_rebuild
  d.settle
end

private def by_id(app, id : String) : CrymbleUI::Widget
  app.root.not_nil!.find_all { |w| w.id == id }.first
end

private def bound_source(w : CrymbleUI::Widget) : CrymbleUI::Source(String) | CrymbleUI::Source(Bool) | CrymbleUI::Source(Int32) | Nil
  w.@bind_source
end

# the bound Source's identity (nil: unbound)
private def bound_id(w : CrymbleUI::Widget) : UInt64?
  w.@bind_source.try(&.object_id)
end

private def cat(*parts : Bytes) : Bytes
  io = IO::Memory.new
  parts.each { |p| io.write(p) }
  io.to_slice
end

describe "binding" do
  it "is the kind bind:<k> of crymbleui's three bind: parameters, offered" do
    dump = CrymbleUIHost::Vocabulary.dump
    dump.should contain("  arg bind bind:bool req")
    dump.should contain("  arg bind bind:i32 req")
    dump.should contain("  arg bind opt:bind:str opt nil")
    dump.should_not contain("has no wire kind (Source")
    dump.should_not match(/^skip element \d+ (checkbox|combo_box) .*bind/m)
  end

  it "a keystroke in a bound input tells the foreign side the value, and builds nothing" do
    app, d, side = bind_app
    d.type("name", "Zed")
    side.events.should eq [{BOUND | 0, "Z"}, {BOUND | 0, "Ze"}, {BOUND | 0, "Zed"}]
    side.builds.should eq 1 # the start's
    input(app, "name").value.should eq "Zed"
  end

  it "a click on a bound checkbox and a pick in a bound combo box tell theirs" do
    app, d, side = bind_app
    d.click("done")
    app.root.not_nil!.find_all { |w| w.id == "pick" }.first.as(CrymbleUI::ComboBox).select_and_close(2, "c")
    side.events.should eq [{BOUND | 1, "true"}, {BOUND | 2, "2"}]
    side.builds.should eq 1
  end

  it "writes each build's value into the kept Source without telling: no event, no loop" do
    app, d, side = bind_app
    first = bound_id(input(app, "name"))
    side.state.name = "abc"
    side.state.checked = true
    rebuild(app, d)
    input(app, "name").value.should eq "abc"
    side.events.should be_empty
    bound_id(input(app, "name")).should eq first
    side.builds.should eq 2
  end

  it "keeps a binding's Source across 1,000 rebuilds: one Source a key, no stability warning, no growth" do
    app, d, side = bind_app
    side.state.rows = ["a", "b"]
    rebuild(app, d)
    w0 = CrymbleUI::Widget::Counters.bind_stability_warnings
    first = bound_id(input(app, "name"))
    kept = app.kept_bindings
    kept.should eq 5
    1000.times { rebuild(app, d) }
    app.kept_bindings.should eq kept
    bound_id(input(app, "name")).should eq first
    CrymbleUI::Widget::Counters.bind_stability_warnings.should eq w0
  end

  it "drops a key no build places: the widget it leaves to is unbound and starts from its build's value" do
    app, d, side = bind_app
    d.type("name", "x")
    side.state.bound = false
    side.state.name = "plain"
    rebuild(app, d)
    app.kept_bindings.should eq 2
    bound_id(input(app, "name")).should be_nil
    input(app, "name").value.should eq "plain"
    side.state.bound = true
    side.state.name = "again"
    rebuild(app, d)
    input(app, "name").value.should eq "again"
    app.kept_bindings.should eq 3
  end

  it "a Source no build keeps tells nothing (a widget of an older tree writing it)" do
    app, d, side = bind_app
    old = bound_source(input(app, "name")).as(CrymbleUI::Source(String))
    side.state.bound = false
    rebuild(app, d)
    old.set("late").should be_true
    side.events.should be_empty
  end

  it "two widgets on one binding share its Source: an edit in one shows in the other at once" do
    app, d, side = bind_app
    side.state.twice = true
    rebuild(app, d)
    d.type("name", "hi")
    input(app, "name2").value.should eq "hi"
    side.events.should eq [{BOUND | 0, "h"}, {BOUND | 0, "hi"}]
    bound_id(input(app, "name2")).should eq bound_id(input(app, "name"))
  end

  it "keys a binding by T too: a key whose value type changes gets a fresh Source, never a cast" do
    app, d, side = bind_app
    side.state.rows = ["a"]
    rebuild(app, d)
    side.state.row_kind = "bool"
    rebuild(app, d)
    row = app.root.not_nil!.find_all { |w| w.id == "row-a" }.first
    bound_source(row.children.first).is_a?(CrymbleUI::Source(Bool)).should be_true
    app.kept_bindings.should eq 4
  end

  it "keys by the innermost container with an id: a moved row keeps its Source, focus and edit" do
    app, d, side = bind_app
    side.state.rows = ["a", "b", "c"]
    rebuild(app, d)
    w0 = CrymbleUI::Widget::Counters.bind_stability_warnings
    b_input = app.root.not_nil!.find_all { |w| w.id == "row-b" }.first.children.first.as(CrymbleUI::TextInput)
    src = bound_id(b_input)
    CrymbleUI::Widget.focus_manager.focus(b_input)
    d.type("!")
    side.state.rows = ["c", "z", "b", "a"]
    rebuild(app, d)
    moved = app.root.not_nil!.find_all { |w| w.id == "row-b" }.first.children.first
    bound_id(moved).should eq src
    CrymbleUI::Widget.focus_manager.focused_widget.try(&.object_id).should eq moved.object_id
    d.type("?")
    moved.as(CrymbleUI::TextInput).value.should eq "vb!?"
    side.events.map(&.[1]).should eq ["vb!", "vb!?"]
    CrymbleUI::Widget::Counters.bind_stability_warnings.should eq w0
  end

  it "keys an element with an id of its own by it: inputs reordered in their container keep their Sources, unwarned" do
    app, d, side = bind_app
    side.state.flat = true
    side.state.rows = ["a", "b", "c"]
    rebuild(app, d)
    w0 = CrymbleUI::Widget::Counters.bind_stability_warnings
    sources = {"a", "b", "c"}.map { |r| bound_id(by_id(app, "in-#{r}")) }
    3.times do
      side.state.rows.reverse!
      rebuild(app, d)
    end
    {"a", "b", "c"}.map { |r| bound_id(by_id(app, "in-#{r}")) }.should eq sources
    CrymbleUI::Widget::Counters.bind_stability_warnings.should eq w0
  end

  it "counts a container's id-less bindings per type: one that stops shifts no binding of another type" do
    app, d, side = bind_app
    side.state.ids = false
    rebuild(app, d)
    w0 = CrymbleUI::Widget::Counters.bind_stability_warnings
    form = by_id(app, "form")
    done, pick = form.children[1], form.children[2]
    {done.class, pick.class}.should eq({CrymbleUI::Checkbox, CrymbleUI::ComboBox})
    sources = {bound_id(done), bound_id(pick)}
    side.state.bound = false
    rebuild(app, d)
    side.state.bound = true
    rebuild(app, d)
    form = by_id(app, "form")
    {bound_id(form.children[1]), bound_id(form.children[2])}.should eq sources
    CrymbleUI::Widget::Counters.bind_stability_warnings.should eq w0
  end

  it "gives id-less bindings of one type under one container a Source each, in order, kept across builds" do
    app, d, side = bind_app
    side.state.flat = true
    side.state.flat_ids = false
    side.state.rows = ["a", "b"]
    rebuild(app, d)
    form = by_id(app, "form")
    first = {bound_id(form.children[3]), bound_id(form.children[4])}
    first[0].should_not eq first[1]
    form.children[4].as(CrymbleUI::TextInput).value.should eq "vb"
    rebuild(app, d)
    form = by_id(app, "form")
    {bound_id(form.children[3]), bound_id(form.children[4])}.should eq first
    app.kept_bindings.should eq 5
  end

  it "a write through the build's handle after the root tells the value (the build's table is live then)" do
    app, d, side = bind_app
    side.state.write_after_root = true
    rebuild(app, d)
    input(app, "name").value.should eq "written after the root"
    side.events.should eq [{BOUND | 0, "written after the root"}]
  end

  it "frees every kept Source at the app's end" do
    app, d, side = bind_app
    app.kept_bindings.should eq 3
    app.forget_bindings
    app.kept_bindings.should eq 0
  end

  describe "refuses" do
    it "a place past the build's values, a place no element placed, two kinds at one place, no values" do
      {"past"         => /binding place 1 before place 0/,
       "no room"      => /binding place 536870912 is past the places an event slot carries \(2\^29\)/,
       "unplaced"     => /2 binding values for 1 bindings placed/,
       "kinds"        => /binding place 0 is a String and a Bool/,
       "none"         => /1 bindings placed and no values sent/,
       "twice"        => /a second section of binding values/,
       "after writes" => /a write through handle 0/, # the writes run to the stream's end: values after them are none
      }.each do |what, why|
        side = Enc::Foreign(Nil).new(nil) do |ui, _|
          ui.el("window", {"title" => "r", "width" => 100, "height" => 100} of String => Enc::V) do
            p = ui.bound("str", "x")
            ui.el("text_input", {"bind" => (what == "past" ? 1 : what == "no room" ? 0x2000_0000 : p)} of String => Enc::V)
            ui.el("checkbox", {"label" => "c", "bind" => p} of String => Enc::V) if what == "kinds"
            ui.bound("str", "y") if what == "unplaced"
          end
        end
        side.mangle = ->(b : Bytes) do
          case what
          when "none"  then b[0, b.size - 11] # the section cut: u16, u32 count, the value "x"
          when "twice" then cat(b, b[b.size - 11, 11])
          when "after writes" # the writes' marker, a write through handle 0, then the values
            cat(b[0, b.size - 11], Bytes[0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0], b[b.size - 11, 11])
          else b
          end
        end
        expect_raises(CrymbleUIHost::Refusal, why) do
          CrymbleUIHost::GenApp.new(side).build
        end
      end
    end
  end
end
