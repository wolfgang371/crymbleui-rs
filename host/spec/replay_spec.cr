require "./spec_helper"

private alias Driver = CrymbleUI::Testing::Driver

private alias Mangled = Enc::Foreign(Twins::TodoState)

# A GenApp that counts the elements it replays: a refused stream replays none
class Counting < CrymbleUIHost::GenApp
  getter replayed = 0

  def replay_element(op : Int32, r : CrymbleUIHost::Reader) : CrymbleUI::Widget?
    @replayed += 1
    super
  end
end

private def todo_bytes(s = Twins::TodoState.new) : Bytes
  ui = Enc::Ui.new
  Twins.todo_build(ui, s)
  ui.bytes.dup
end

private def refused(bytes : Bytes, message : Regex) : Nil
  f = Mangled.new(Twins::TodoState.new) { |ui, s| Twins.todo_build(ui, s) }
  f.mangle = ->(_b : Bytes) { bytes }
  app = Counting.new(f)
  ex = expect_raises(CrymbleUIHost::Refusal) { app.build }
  ex.message.not_nil!.should match message
  app.replayed.should eq 0
  app.generation.should eq 0
end

private def u16(v) : Bytes
  Bytes.new(2).tap { |b| IO::ByteFormat::LittleEndian.encode(v.to_u16, b) }
end

private def op_of(name : String, block : String) : Enc::Op
  Enc.dump.op("element", name).find! { |o| o.block.starts_with?(block) }
end

describe "a stream the vocabulary refuses" do
  it "is refused at every truncation, naming the byte, and replays nothing" do
    full = todo_bytes
    (0...full.size).each { |cut| refused(full[0, cut], /truncated|at byte #{cut} of #{cut}/) }
  end

  it "refuses an unknown op, a skipped op with its reason, bytes after the root, a second root, an empty build, a marker with no write" do
    refused(u16(9999), /no element op 9999 \(the vocabulary has \d+\)/)
    skipped = Enc.dump.ops.find! { |o| o.set == "element" && !o.offered && o.name == "widget" }
    refused(u16(skipped.op), /element op #{skipped.op} \(widget\) is not offered: w: a Widget instance/)
    full = todo_bytes
    refused(Bytes.new(full.size + 1) { |i| i < full.size ? full[i] : 0_u8 }, /truncated: u16 needs 2 bytes, 1 left/)
    refused(full + u16(0), /a second root element \(vstack\) after the build's root: a build has one root, statements may follow it/)
    composite = Enc.dump.ops.find! { |o| o.set == "compose" && o.offered }
    refused(full + u16(composite.op), /a second root element \(#{composite.name} \(a composite's\)\) after the build's root/)
    refused(Bytes.empty, /an empty build: a build's root is a widget/)
    # the writes' marker is sent only before writes: one with none after it is no foreign side's
    refused(full + u16(0xFFFF), /u16 0xFFFF and no write after it: a build's writes follow it, and it is sent only before writes \(at byte #{full.size + 2} of #{full.size + 2}\)/)
  end

  it "takes the last of a setter given twice, as a Rust builder's `.id(a).id(b)` reads" do
    text = op_of("text", "none")
    window = op_of("window", "children")
    w = CrymbleUIHost::Writer.new
    w.u16(window.op.to_u16); w.str("w"); w.i32(100); w.i32(100); w.u8(0xFF_u8)
    w.u16(text.op.to_u16); w.str("t")
    w.u8(text.slot("id").to_u8); w.u8(1_u8); w.str("first")
    w.u8(text.slot("id").to_u8); w.u8(1_u8); w.str("last"); w.u8(0xFF_u8)
    w.u16(0xFFFF_u16)
    f = Mangled.new(Twins::TodoState.new) { |ui, s| Twins.todo_build(ui, s) }
    bytes = w.to_slice.dup
    f.mangle = ->(_b : Bytes) { bytes }
    d = Driver.new(CrymbleUIHost::GenApp.new(f), 100, 100)
    d.present?("last").should be_true
    d.present?("first").should be_false
  end

  it "refuses a slot the op has not, a required argument as a setter, a required block missing" do
    text = op_of("text", "none")
    w = CrymbleUIHost::Writer.new
    w.u16(text.op.to_u16); w.str("t"); w.u8(77_u8)
    refused(w.to_slice.dup, /text has no setter slot 77/)
    w.clear; w.u16(text.op.to_u16); w.str("t"); w.u8(0_u8); w.str("again")
    refused(w.to_slice.dup, /text has no setter slot 0 \(a required argument is no setter\)/)
    button = op_of("button", "cb(")
    w.clear; w.u16(button.op.to_u16); w.str("b"); w.u8(0xFF_u8)
    refused(w.to_slice.dup, /button: its block \(slot #{button.params.size}\) is required and not given/)
  end

  it "refuses a value of another kind where the bytes do not decode: a float for an int, a string for an enum, a Bool of 2" do
    window = op_of("window", "children")
    w = CrymbleUIHost::Writer.new
    w.u16(window.op.to_u16); w.str("t"); w.f64(420.0); w.i32(400); w.u8(0xFF_u8); w.u16(0xFFFF_u16)
    refused(w.to_slice.dup, /truncated|setter slot|no setter/)
    scroll = op_of("scroll_view", "children")
    w.clear; w.u16(scroll.op.to_u16); w.u8(scroll.slot("direction").to_u8); w.str("Vertical"); w.u8(0xFF_u8); w.u16(0xFFFF_u16)
    refused(w.to_slice.dup, /8 is no CrymbleUI::ScrollDirection/)
    w.clear; w.u16(scroll.op.to_u16); w.u8(scroll.slot("keep_content_width").to_u8); w.u8(2_u8); w.u8(0xFF_u8); w.u16(0xFFFF_u16)
    refused(w.to_slice.dup, /a Bool is 0 or 1, not 2/)
    w.clear; w.u16(scroll.op.to_u16); w.u8(scroll.slot("id").to_u8); w.u8(5_u8); w.u8(0xFF_u8); w.u16(0xFFFF_u16)
    refused(w.to_slice.dup, /a nil tag is 0 or 1, not 5/)
    combo = op_of("combo_box", "none")
    w.clear; w.u16(combo.op.to_u16); w.u8(combo.slot("items").to_u8); w.u32(0x7FFFFFFF_u32); w.u8(0xFF_u8)
    refused(w.to_slice.dup, /a count of 2147483647 cannot fit/)
    w.clear; w.u16(scroll.op.to_u16); w.u8(scroll.slot("id").to_u8); w.u8(1_u8); w.u32(2_u32); w.u8(0xC3_u8); w.u8(0x28_u8)
    w.u8(0xFF_u8); w.u16(0xFFFF_u16)
    refused(w.to_slice.dup, /a string is not UTF-8/)
  end

  it "refuses blocks nested deeper than the limit before its stack could overflow" do
    vstack = op_of("vstack", "children")
    w = CrymbleUIHost::Writer.new
    (CrymbleUIHost::MAX_DEPTH + 2).times { w.u16(vstack.op.to_u16); w.u8(0xFF_u8) }
    refused(w.to_slice.dup, /nested deeper than #{CrymbleUIHost::MAX_DEPTH} blocks/)
    deep = CrymbleUIHost::Writer.new
    1_000_000.times { deep.u16(vstack.op.to_u16); deep.u8(0xFF_u8) }
    refused(deep.to_slice.dup, /nested deeper than/)
  end
end

describe "a refused rebuild of a live app" do
  it "keeps the tree on screen working; the refused build's actions never become live; the next good build shows" do
    f = Mangled.new(Twins::TodoState.new) { |ui, s| Twins.todo_build(ui, s) }
    app = CrymbleUIHost::GenApp.new(f)
    d = Driver.new(app, 420, 400)
    d.click("inc")
    d.text("count").should eq "Count: 1"
    before = Arms.pixels(d)
    live = app.generation
    f.mangle = ->(b : Bytes) { b[0, b.size - 3] }
    # crymbleui retries a rebuild that raised at every frame (it still wants it): settle's ten frames, ten refusals
    CrymbleUI::Testing::TestRenderer.expect_swallowed(10, /truncated/) { d.click("inc") }
    f.state.count.should eq 2 # the action ran; its rebuild was refused
    app.generation.should eq live
    d.text("count").should eq "Count: 1"
    Arms.pixels(d).should eq before
    f.mangle = nil
    d.click("inc") # the tree on screen still fires: its build is the live one
    d.text("count").should eq "Count: 3"
    app.generation.should eq live + 1
  end

  it "keeps the tree on screen live when crymbleui refuses what a stream that decodes builds" do
    f = Mangled.new(Twins::TodoState.new) { |ui, s| Twins.todo_build(ui, s) }
    app = CrymbleUIHost::GenApp.new(f)
    d = Driver.new(app, 420, 400)
    ui = Enc::Ui.new
    ui.el("window", {"title" => "t", "width" => 420, "height" => 400} of String => Enc::V) do
      ui.el("vstack") { ui.el("tab", {"text" => "lost"} of String => Enc::V) }
    end
    misplaced = ui.bytes.dup
    f.mangle = ->(_b : Bytes) { misplaced }
    CrymbleUI::Testing::TestRenderer.expect_swallowed(10, /must be used inside a tabs block/) { d.click("inc") }
    d.text("count").should eq "Count: 0"
    f.mangle = nil
    d.click("inc") # the tree on screen is the live build's: its action fires
    f.state.count.should eq 2
    d.text("count").should eq "Count: 2"
  end

  it "refuses an action of an older build" do
    app, f = Twins.todo_app
    d = Driver.new(app, 420, 400)
    stale = d.find("inc").as(CrymbleUI::Button)
    d.click("inc")
    expect_raises(CrymbleUIHost::Refusal, /an action of build 1 fired while build 2 is live/) { stale.trigger_click }
    f.state.count.should eq 1
  end
end

# A Calls whose def calls again before it returns, as a def that went back into the foreign side would
class NestingCalls < CrymbleUIHost::Calls
  property inner : {Int32, Bytes}? = nil

  def replay_call(op : Int32, r__ : CrymbleUIHost::Reader, w__ : CrymbleUIHost::Writer) : Nil
    if i = @inner
      @inner = nil
      call(*i)
    end
    super
  end
end

describe CrymbleUIHost::Calls do
  it "refuses a call made while another runs, and answers the next one" do
    hex = Enc.dump.ops.find! { |x| x.name == "Color.from_hex" }
    ui = Enc::Ui.new
    ui.write(hex, {"hex" => "#102030"} of String => Enc::V, nil, nil) { }
    calls = NestingCalls.new
    calls.inner = {hex.op, ui.bytes.dup}
    expect_raises(CrymbleUIHost::Refusal, "call op #{hex.op}: called while another call runs (a def that calls back into the foreign side)") do
      calls.call(hex.op, ui.bytes)
    end
    calls.call(hex.op, ui.bytes).should eq Bytes[0x10, 0x20, 0x30, 255]
  end

  it "answers measure_text as crymbleui measures a Text, inside a callback only" do
    o = Enc.dump.ops.find! { |x| x.set == "query" && x.name == "measure_text" }
    ui = Enc::Ui.new
    ui.write(o, {"text" => "Hello, Ann", "font_scale" => 2} of String => Enc::V, nil, nil) { }
    r = CrymbleUIHost::Reader.new(CrymbleUIHost::Host.in_callback_of(nil) { CrymbleUIHost::Calls.new.call(o.op, ui.bytes) })
    want = CrymbleUI::Widget.measure_text("Hello, Ann", CrymbleUI::FontSizing.calculate_size(2))
    {r.f64, r.f64}.should eq({want.width, want.height})
    r.done?.should be_true
    expect_raises(CrymbleUIHost::Refusal, "measure_text: a query answers a callback while it runs (a custom widget's measure or paint); none runs") do
      CrymbleUIHost::Calls.new.call(o.op, ui.bytes)
    end
  end

  it "answers a value struct's method and class method by the dump's kinds" do
    calls = CrymbleUIHost::Calls.new
    inter = Enc.dump.ops.find! { |x| x.name == "Rect.intersection" }
    ui = Enc::Ui.new
    ui.write(inter, {"self" => [0.0, 0.0, 10.0, 10.0] of Enc::V, "other" => [5.0, 5.0, 10.0, 10.0] of Enc::V} of String => Enc::V, nil, nil) { }
    r = CrymbleUIHost::Reader.new(calls.call(inter.op, ui.bytes))
    r.u8.should eq 1
    {r.f64, r.f64, r.f64, r.f64}.should eq({5.0, 5.0, 5.0, 5.0})
    ui = Enc::Ui.new
    ui.write(inter, {"self" => [0.0, 0.0, 1.0, 1.0] of Enc::V, "other" => [5.0, 5.0, 1.0, 1.0] of Enc::V} of String => Enc::V, nil, nil) { }
    calls.call(inter.op, ui.bytes).should eq Bytes[0]
    hex = Enc.dump.ops.find! { |x| x.name == "Color.from_hex" }
    ui = Enc::Ui.new
    ui.write(hex, {"hex" => "#102030"} of String => Enc::V, nil, nil) { }
    calls.call(hex.op, ui.bytes).should eq Bytes[0x10, 0x20, 0x30, 255]
  end

  it "refuses an unknown op, a skipped one, arguments that do not decode or run past" do
    calls = CrymbleUIHost::Calls.new
    expect_raises(CrymbleUIHost::Refusal, /no call op 9999/) { calls.call(9999, Bytes.empty) }
    eq = Enc.dump.ops.find! { |x| x.name == "Rect.==" }
    expect_raises(CrymbleUIHost::Refusal, /call op #{eq.op} \(Rect.==\) is not offered: not a method name/) { calls.call(eq.op, Bytes.empty) }
    m = Enc.dump.ops.find! { |x| x.set == "query" && x.name == "measure_text" }
    expect_raises(CrymbleUIHost::Refusal, /truncated/) { calls.call(m.op, Bytes[1, 0, 0, 0]) }
    expect_raises(CrymbleUIHost::Refusal, /call op #{m.op}: 1 bytes follow its arguments/) { calls.call(m.op, Bytes[0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0]) }
    quit = Enc.dump.ops.find! { |x| x.set == "command" && x.name == "quit" }
    expect_raises(CrymbleUIHost::Refusal, /a command needs a running app/) { calls.call(quit.op, Bytes[0xFF]) }
  end

  it "runs quit and after on the app; a command block fires its slot whatever build is live" do
    app, f = Twins.todo_app
    d = Driver.new(app, 420, 400)
    calls = CrymbleUIHost::Calls.new(app)
    quits = 0
    app.quit_callback = -> { quits += 1; nil }
    quit = Enc.dump.ops.find! { |x| x.set == "command" && x.name == "quit" }
    calls.call(quit.op, Bytes[0xFF]).should eq Bytes.empty
    quits.should eq 1
    after = Enc.dump.ops.find! { |x| x.set == "command" && x.name == "after" }
    fired = 0
    ui = Enc::Ui.new
    slot = f.command_slot { fired += 1; f.state.count = 40 }
    ui.write(after, {"delay" => 2.seconds} of String => Enc::V, slot, nil) { }
    calls.call(after.op, ui.bytes)
    d.click("inc") # a rebuild between: the command is no build's
    d.advance(1.0)
    fired.should eq 0
    d.advance(1.5)
    fired.should eq 1
    d.text("count").should eq "Count: 40"
  end
end

describe CrymbleUIHost::ForeignWidget do
  it "is named in its path id by its id, else by the label its foreign type answers, else by its class" do
    gauge = Twins::Answers.gauge(0.5, 1.0).as(Array(Enc::V))
    labelled = (gauge + ["Level"] of Enc::V).as(Enc::V)
    f = Enc::Foreign(Twins::TodoState).new(Twins::TodoState.new) do |ui, _|
      ui.el("vstack", {"id" => "v"} of String => Enc::V) do
        ui.el("custom", {"widget" => labelled, "id" => "g"} of String => Enc::V)
        ui.el("custom", {"widget" => labelled} of String => Enc::V)
        ui.el("custom", {"widget" => gauge.as(Enc::V)} of String => Enc::V)
      end
    end
    root = CrymbleUIHost::GenApp.new(f).build
    root.children.map(&.path_id).should eq ["v/g", "v/Level", "v/ForeignWidget"]
    root.children.map(&.as(CrymbleUIHost::ForeignWidget).label).should eq ["Level", "Level", nil]
  end
end
