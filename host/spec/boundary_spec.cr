require "./spec_helper"
require "../src/crymbleui_host/abi"

# THE TABLE, as the foreign side calls it: through its function pointers' Crystal bodies (ABI), with a foreign side
# written in Crystal behind C callbacks (CSide). Each example runs on a pinned thread, as the static entry runs the
# foreign entry (the headless app's counters open only there).
private alias ABI = CrymbleUIHost::ABI

# A live write of a custom widget's data, as crymbleui's reactivity takes one (no build): the spec's own door - an app
# has none, its custom widget's data is written by its build (no setter: a setter would be a property a handle writes)
class CrymbleUIHost::ForeignWidget
  def write_live(bytes : Bytes) : Nil
    self.data = bytes
  end
end

# A foreign side behind the C callbacks: the build and the events of `foreign`, with faults to plant
class CSide
  getter foreign : Enc::Foreign(Twins::TodoState)
  property fail_build = false
  property fail_event = false
  # what every event after the start answers instead of the foreign side's (0 done, 1 rebuild, 2 none of the app's
  # code ran)
  property event_answer : Int32? = nil
  property fail_measure = false
  property fail_paint = false
  # a paint list of its own instead of the gauge's (the refusal spec)
  property paint_list : Bytes? = nil
  property during_measure : Proc(Nil)? = nil
  getter measures = 0
  getter paints = 0
  @list = Bytes.empty
  property during_event : Proc(Nil)? = nil
  # what its start does (it has none otherwise), and whether the start answers "rebuild" (a start that wrote the state)
  property on_start : Proc(Nil)? = nil
  property start_rebuilds = false
  getter events = [] of UInt32
  @kept = Bytes.empty
  # every answer (the build's bytes, a paint list) written into ONE buffer of its own, overwritten whole each time,
  # as a foreign side may reuse its buffers once the host has had them: the host keeps nothing of them
  property one_buffer = false
  @buffer = Bytes.new(65536)
  # the data its last measure and its last paint were handed
  getter measured_data = Bytes.empty
  getter painted_data = Bytes.empty
  @box = Pointer(Void).null # this side, as the callbacks' user: kept here, so the GC keeps it

  def initialize(@foreign = Enc::Foreign(Twins::TodoState).new(Twins::TodoState.new) { |ui, s| Twins.todo_build(ui, s) })
  end

  def callbacks : LibCrymbleUI::Callbacks
    @box = Box.box(self) if @box.null?
    cb = LibCrymbleUI::Callbacks.new
    cb.user = @box
    cb.build = ->(u : Void*, o : UInt8**, n : LibC::SizeT*) { Box(CSide).unbox(u).build(o, n) }.pointer
    cb.event = ->(u : Void*, s : UInt32, p : UInt8*, n : LibC::SizeT) { Box(CSide).unbox(u).event(s, Bytes.new(p, n)) }.pointer
    cb.measure = ->(u : Void*, k : UInt32, d : UInt8*, n : LibC::SizeT, c : Float64*, o : Float64*) do
      Box(CSide).unbox(u).measure(k, Bytes.new(d, n), c, o)
    end.pointer
    cb.paint = ->(u : Void*, k : UInt32, d : UInt8*, n : LibC::SizeT, b : Float64*, o : UInt8**, on : LibC::SizeT*) do
      Box(CSide).unbox(u).paint(k, Bytes.new(d, n), b, o, on)
    end.pointer
    cb.kinds = ->(u : Void*) { Box(CSide).unbox(u).foreign.kinds.to_i32 }.pointer
    unless @no_answer
      cb.answer = ->(u : Void*, sl : UInt32, a : UInt8*, n : LibC::SizeT, o : UInt8**, on : LibC::SizeT*) do
        Box(CSide).unbox(u).answer_fn(sl, Bytes.new(a, n), o, on)
      end.pointer
    end
    cb
  end

  # its function arguments' answers (nil: the answer callback fails), and whether it passes no answer function at all
  property answer_with : Proc(UInt32, Bytes, Bytes)? = nil
  property no_answer = false
  getter answers = 0
  @answered = Bytes.empty

  def answer_fn(slot : UInt32, args : Bytes, o : UInt8**, n : LibC::SizeT*) : Int32
    if slot == CrymbleUIHost::Host::BACKGROUND # the background, as its Crystal foreign side answers it (none by default)
      @answered = answer(foreign.background)
    else
      @answers += 1
      f = @answer_with || return -1
      @answered = answer(f.call(slot, args))
    end
    o.value = @answered.to_unsafe
    n.value = LibC::SizeT.new(@answered.size)
    0
  end

  def measure(kind : UInt32, data : Bytes, c : Float64*, o : Float64*) : Int32
    @measures += 1
    @measured_data = data.dup
    @during_measure.try(&.call)
    return -1 if @fail_measure
    s = Twins::Answers.measure(kind, data, CrymbleUI::BoxConstraints.new(c[0], c[1], c[2], c[3]))
    o[0] = s.width
    o[1] = s.height
    0
  end

  def paint(kind : UInt32, data : Bytes, b : Float64*, o : UInt8**, n : LibC::SizeT*) : Int32
    @paints += 1
    @painted_data = data.dup
    return -1 if @fail_paint
    @list = answer(@paint_list || Twins::Answers.paint(kind, data, CrymbleUI::Rect.new(b[0], b[1], b[2], b[3])))
    o.value = @list.to_unsafe
    n.value = LibC::SizeT.new(@list.size)
    0
  end

  getter builds_asked = 0

  # what its build does before it writes its bytes (a call from inside the build)
  property during_build : Proc(Nil)? = nil

  def build(o : UInt8**, n : LibC::SizeT*) : Int32
    @builds_asked += 1
    @during_build.try(&.call)
    return -1 if @fail_build
    @kept = answer(@foreign.build_bytes.dup)
    o.value = @kept.to_unsafe
    n.value = LibC::SizeT.new(@kept.size)
    0
  end

  # `bytes` as the answer: itself, or with `one_buffer` copied into the one buffer, which is scribbled over first
  private def answer(bytes : Bytes) : Bytes
    return bytes unless @one_buffer
    @buffer.fill(0xEE_u8)
    bytes.copy_to(@buffer)
    @buffer[0, bytes.size]
  end

  def event(slot : UInt32, payload : Bytes) : Int32
    if slot == CrymbleUIHost::Host::START
      @on_start.try(&.call)
      return @start_rebuilds ? 1 : 0
    end
    @events << slot
    return 0 if slot == CrymbleUIHost::GenApp::HOOKS_LEFT # its hooks are the host's slots alone: nothing to free
    @during_event.try(&.call)
    return -1 if @fail_event
    @event_answer.try { |rc| return rc }
    @foreign.event(slot, payload) ? 1 : 0
  end
end

# A Crystal app whose on_start asks for a timer and, when it `writes`, calls a `state` setter: it counts its builds
private class StartTwin < CrymbleUI::App
  state count : Int32 = 0
  getter builds = 0

  def initialize(@writes : Bool)
  end

  def build : CrymbleUI::Widget
    @builds += 1
    window("Counter", 200, 100) { vstack { text("Count: #{count}", id: "count") } }
  end

  def on_start
    after(500.milliseconds) { self.count += 1000 }
    self.count = 7 if @writes
  end
end

private def start(side : CSide) : Int32
  cb = side.callbacks
  ABI.start(pointerof(cb))
end

private def act(h : Int32, code : Int32, target = "", arg = Bytes.empty) : Int32
  ABI.act(h, code.to_u32, target.to_unsafe, LibC::SizeT.new(target.bytesize), arg.to_unsafe, LibC::SizeT.new(arg.size))
end

private def query(h : Int32, code : Int32, id = "") : {Int32, Bytes}
  p = Pointer(UInt8).null
  n = LibC::SizeT.new(0)
  rc = ABI.query(h, code.to_u32, id.to_unsafe, LibC::SizeT.new(id.bytesize), pointerof(p), pointerof(n))
  {rc, rc < 0 ? Bytes.empty : Bytes.new(p, n).dup}
end

private def call(op : Int32, args : Bytes) : Int32
  p = Pointer(UInt8).null
  n = LibC::SizeT.new(0)
  ABI.call(op.to_u32, args.to_unsafe, LibC::SizeT.new(args.size), pointerof(p), pointerof(n))
end

private def last_error : String
  p = Pointer(UInt8).null
  n = LibC::SizeT.new(0)
  ABI.last_error(pointerof(p), pointerof(n))
  String.new(p, n)
end

private def f64(v : Float64) : Bytes
  CrymbleUIHost::Session.f64_bytes(v)
end

# A body on a pinned thread, the app it started dropped after it whatever happens
private def pinned(&block : -> Nil) : Nil
  CrymbleUI.on_gui_thread do
    block.call
  ensure
    CrymbleUIHost::Headless.live.try(&.finish)
  end
end

# `after(delay) { slot }`: the call's arguments as the foreign side writes them (a command's block: its slot after the
# required arguments, at the parameter count)
private def after_args(delay : Time::Span, slot : UInt32) : Bytes
  w = CrymbleUIHost::Writer.new
  w.i64(delay.total_nanoseconds.to_i64)
  w.u8(1_u8)
  w.u32(slot)
  w.u8(0xFF_u8)
  w.to_slice.dup
end

private def op(set : String, name : String) : Int32
  Enc.dump.op(set, name).first.op
end

describe "the table" do
  it "carries the boundary's size and the hash of the dump this library derives" do
    t = ABI.table.value
    t.header.table_size.should eq sizeof(LibCrymbleUI::Table)
    vocab = File.read("#{__DIR__}/../../rust/crymbleui/vocab.txt")
    t.header.vocabulary.should eq CrymbleUIHost.hash_of(vocab)
    t.header.wire.should eq vocab.lines[1].lchop("wire ").to_u32 # the foreign side names both revisions on a mismatch
    [t.start, t.run, t.drop, t.act, t.query, t.call, t.last_error].none?(&.null?).should be_true
  end

  it "starts one headless app at a time, at its window's size, and drops it" do
    pinned do
      side = CSide.new
      h = start(side)
      h.should be > 0
      query(h, 5)[1].size.should eq 420 * 400 * 4
      start(CSide.new).should eq -1
      last_error.should contain "a headless app is live (#{h})"
      ABI.drop(h).should eq 0
      ABI.drop(h).should eq -1
      last_error.should contain "no headless app #{h}"
      h2 = start(side)
      h2.should be > h
      act(h, 1, "inc").should eq -1
      ABI.drop(h2).should eq 0
    end
  end

  it "acts by target and reads by id: click, type, wheel, press, advance, rebuild" do
    pinned do
      side = CSide.new
      h = start(side)
      act(h, 1, "inc").should eq 0
      act(h, 1, "inc").should eq 0
      query(h, 1, "count")[1].should eq "Count: 2".to_slice
      act(h, 2, "name", "Ann".to_slice).should eq 0
      query(h, 1, "hello")[1].should eq "Hello, Ann".to_slice
      act(h, 4, "", "Enter".to_slice).should eq 0
      query(h, 2, "row_a")[0].should eq 1
      query(h, 2, "row_b")[0].should eq 0
      query(h, 3, "show_done")[0].should eq 0
      act(h, 1, "show_done").should eq 0
      query(h, 3, "show_done")[0].should eq 1
      query(h, 2, "row_b")[0].should eq 1
      act(h, 3, "list", f64(-3.0)).should eq 0
      IO::ByteFormat::LittleEndian.decode(Float64, query(h, 4, "list")[1]).should be > 0.0
      act(h, 5, "", f64(0.5)).should eq 0
      side.foreign.state.count = 7
      act(h, 6).should eq 0
      query(h, 1, "count")[1].should eq "Count: 7".to_slice
      ABI.drop(h)
    end
  end

  it "answers the text drawn since the last ask, and counters" do
    pinned do
      h = start(CSide.new)
      first = CrymbleUIHost::Reader.new(query(h, 6)[1])
      first.u32.should be > 0
      CrymbleUIHost::Reader.new(query(h, 6)[1]).u32.should eq 0 # nothing drew since
      act(h, 1, "inc")
      r = CrymbleUIHost::Reader.new(query(h, 6)[1])
      log = Array.new(r.u32) { {r.str, r.f64} }
      log.map(&.[0]).should contain "Count: 1"
      c = CrymbleUIHost::Reader.new(query(h, 7)[1])
      builds, actions = c.i64, c.i64
      {builds, actions}.should eq({3_i64, 1_i64}) # two to start (the first gives the window's size), one after the click
      measures, paints, cells = c.i64, c.i64, c.i64
      {measures > 0, paints > 0, cells}.should eq({true, true, 0_i64}) # the gauge
      instructions, in_builds = c.i64, c.i64
      if instructions >= 0 # perf counters here
        instructions.should be > in_builds
        in_builds.should be > 0
      end
      c.i64.should be > 0 # the GC bytes asked
      layouts, primitives, calls = c.i64, c.i64, c.i64
      layouts.should be > 0
      primitives.should be > 0
      calls.should eq 0 # the Crystal foreign side calls nothing back
      in_measures, in_paints = c.i64, c.i64
      if instructions >= 0
        in_measures.should be > 0
        in_paints.should be > 0
        (in_measures + in_paints).should be < instructions
      else
        {in_measures, in_paints}.should eq({-1_i64, -1_i64})
      end
      c.i64.should eq 0 # the matrix structures asked: the todo app places none
      c.i64.should eq 0 # the events that told matrix cells left
      c.i64.should eq 0 # the functions' answers asked: the todo app places none
      c.i64.should eq 0 # the tiles of matrix spans asked: the todo app places no matrix
      c.i64.should eq 0 # the matrix adapter defs' answers asked: the todo app places no matrix
      c.done?.should be_true
      live = CrymbleUIHost::Reader.new(query(h, 8)[1])
      live.i64.should be > 0 # the GC's live bytes
      live.done?.should be_true
      ABI.drop(h)
    end
  end

  # The Crystal twin of rust/crymbleui/tests/headless.rs's start tests: crymbleui builds a Crystal app again after its
  # on_start only when a `state` setter ran there; the host builds again after a start that answered "rebuild" alike
  it "builds once more after the start only when it rebuilds: a Crystal app's on_start through a setter, alike" do
    {false, true}.each do |writes|
      twin = StartTwin.new(writes)
      CrymbleUIHost::Session.new(twin).close
      twin.builds.should eq(writes ? 3 : 2) # two to start (the first gives the window's size), one after the setter
      pinned do
        side = CSide.new
        side.start_rebuilds = writes
        h = start(side)
        CrymbleUIHost::Reader.new(query(h, 7)[1]).i64.should eq twin.builds
        ABI.drop(h)
      end
    end
  end

  it "refuses an unknown act, query or target, and reports why" do
    pinned do
      h = start(CSide.new)
      act(h, 99).should eq -1
      last_error.should contain "no act 99"
      query(h, 99)[0].should eq -1
      last_error.should contain "no query 99"
      act(h, 1, "nope").should eq -1
      last_error.should contain %(no widget is "nope")
      query(h, 1, "nope")[0].should eq -1
      query(h, 4, "count")[0].should eq -1
      last_error.should contain "is no ScrollView"
      act(h, 3, "list", Bytes.new(3)).should eq -1
      last_error.should contain "8 bytes, not 3"
      ABI.drop(h)
    end
  end

  it "a failed callback poisons the app: the act that caused it answers 1, no callback of it runs again" do
    pinned do
      side = CSide.new
      h = start(side)
      side.fail_event = true
      act(h, 1, "inc").should eq 1
      last_error.should contain "the event callback failed"
      side.fail_event = false
      n = side.events.size
      act(h, 1, "inc").should eq -1
      last_error.should contain "the app failed before"
      side.events.size.should eq n
      query(h, 1, "count")[1].should eq "Count: 0".to_slice # reads still answer
      CrymbleUIHost::Headless.of(h).host.background.should eq Bytes.empty # the background: crymbleui's, nothing asked
      ABI.drop(h).should eq 0
    end
  end

  it "a failed build poisons the app; a first build that fails starts nothing" do
    pinned do
      side = CSide.new
      h = start(side)
      side.fail_build = true
      act(h, 1, "inc").should eq 1
      last_error.should contain "the build callback failed"
      ABI.drop(h)
      # a rebuild in a frame (crymbleui's frame retries a build that raised): the poisoned app is asked once
      side = CSide.new
      h = start(side)
      side.fail_build = true
      asked = side.builds_asked
      act(h, 6).should eq 1
      side.builds_asked.should eq asked + 1
      ABI.drop(h)
      bad = CSide.new
      bad.fail_build = true
      start(bad).should eq -1
      CrymbleUIHost::Headless.live.should be_nil
    end
  end

  it "refuses Theme.set from inside a build by name: the call answers -1, the theme stays, the build goes on" do
    pinned do
      side = CSide.new
      h = start(side)
      w = CrymbleUIHost::Writer.new
      w.i32(CrymbleUI::Theme.available.index!(:dark))
      w.u8(0xFF_u8)
      args = w.to_slice.dup
      said = [] of {Int32, String}
      side.during_build = -> { said << {call(op("query", "Theme.set"), args), last_error}; nil }
      act(h, 1, "inc").should eq 0
      said.size.should eq 1
      said[0][0].should eq -1
      said[0][1].should start_with "Theme.set belongs in a callback or in start, not in build: "
      CrymbleUI::Theme.current_name.should eq :light
      side.during_build = nil
      ABI.drop(h)
    end
  end

  it "a build the replay refuses is a failed callback too" do
    pinned do
      side = CSide.new
      h = start(side)
      side.foreign.mangle = ->(b : Bytes) { b[0, b.size - 1] }
      act(h, 1, "inc").should eq 1
      last_error.should match /truncated/
      act(h, 1, "inc").should eq -1
      ABI.drop(h)
    end
  end

  it "from a callback only call and last_error: start, act, query, drop answer -1, and a drop ends the app after its act" do
    pinned do
      side = CSide.new
      h = start(side)
      answers = [] of {Int32, String}
      side.during_event = -> do
        cb = side.callbacks
        answers << {ABI.start(pointerof(cb)), last_error}
        answers << {act(h, 1, "inc"), last_error}
        answers << {query(h, 1, "count")[0], last_error}
        answers << {ABI.drop(h), last_error}
        answers << {call(op("command", "quit"), Bytes[0xFF]), ""}
        nil
      end
      act(h, 1, "inc").should eq 0
      answers.map(&.[0]).should eq [-1, -1, -1, -1, 0]
      answers[0, 4].each_with_index { |(_, m), i| m.should eq "#{%w[start act query drop][i]}: not from a callback" }
      CrymbleUIHost::Headless.live.should be_nil # the drop asked inside it ended the app when the act returned
      ABI.drop(h).should eq -1
    end
  end

  it "runs a command's block after its delay; a drop cancels the timers still pending" do
    pinned do
      side = CSide.new
      fired = 0
      slot = side.foreign.command_slot { |_r| fired += 1 }.to_u32!
      arm = true # the next event asks for a timer
      side.during_event = -> do
        call(op("command", "after"), after_args(1.second, slot)).should eq 0 if arm
        arm = false
        nil
      end
      h = start(side)
      act(h, 1, "inc").should eq 0
      app = CrymbleUIHost::Headless.of(h).app
      app.pending_timers.should eq 1
      act(h, 5, "", f64(1.1)).should eq 0
      fired.should eq 1
      app.pending_timers.should eq 0
      arm = true
      act(h, 1, "inc").should eq 0 # another, pending at the drop
      app.pending_timers.should eq 1
      scheduler = CrymbleUI::Widget.scheduler
      ABI.drop(h).should eq 0
      app.pending_timers.should eq 0
      CrymbleUI::Clock.advance(2.seconds)
      scheduler.run_expired_timers
      fired.should eq 1
    end
  end

  it "reads the event callback's three answers - 0 done, 1 rebuild, 2 none of the app's code ran - and fails on another" do
    pinned do
      side = CSide.new
      h = start(side)
      host = CrymbleUIHost::Headless.of(h).host
      {0 => false, 1 => true, 2 => nil}.each do |rc, read|
        side.event_answer = rc
        host.event(0_u32, Bytes.empty).should eq read
      end
      side.event_answer = 3
      expect_raises(Exception, /the event callback answered 3/) { host.event(0_u32, Bytes.empty) }
      ABI.drop(h)
    end
  end

  it "an ended app keeps no binding: the drop forgets every Source it kept, and none tells" do
    pinned do
      bound = Enc::Foreign(Twins::TodoState).new(Twins::TodoState.new) do |ui, _|
        ui.el("window", {"title" => "b", "width" => 200, "height" => 100} of String => Enc::V) do
          ui.el("text_input", {"bind" => ui.bound("str", "x"), "id" => "in"} of String => Enc::V)
        end
      end
      side = CSide.new(bound)
      h = start(side)
      headless = CrymbleUIHost::Headless.of(h)
      app = headless.app
      source = headless.session.driver.find("in").@bind_source.as(CrymbleUI::Source(String))
      app.kept_bindings.should eq 1
      ABI.drop(h).should eq 0
      app.kept_bindings.should eq 0
      source.set("after the end").should be_true # a widget of the ended app writing it: nothing is called
      side.events.should be_empty
    end
  end

  it "an ended app's host calls nothing: after a drop, and after a start that failed, whatever still holds it" do
    pinned do
      side = CSide.new
      h = start(side)
      host = CrymbleUIHost::Headless.of(h).host
      ABI.drop(h).should eq 0
      asked = side.builds_asked
      expect_raises(CrymbleUIHost::ForeignError, /the app ended/) { host.event(0_u32, Bytes.empty) }
      expect_raises(CrymbleUIHost::ForeignError, /the app ended/) { host.build_bytes }
      host.background.should eq Bytes.empty # the background: crymbleui's, nothing asked
      {side.events, side.builds_asked}.should eq({[] of UInt32, asked})
      # a start that fails after its start asked for a timer (crymbleui raises in the first frame): the failed start
      # cancelled the timer, so nothing is called
      bad = CSide.new
      fired = 0
      slot = bad.foreign.command_slot { |_r| fired += 1 }.to_u32!
      bad.on_start = -> do
        call(op("command", "after"), after_args(1.second, slot)).should eq 0
        raise "the first frame fails"
      end
      start(bad).should eq -1
      last_error.should eq "the first frame fails"
      CrymbleUI::Clock.advance(2.seconds)
      CrymbleUI::Widget.scheduler.run_expired_timers # no raise: the ended host is not asked
      {fired, bad.events}.should eq({0, [] of UInt32})
    end
  end

  it "a call outside a callback has no app: a method answers, a query and a command are refused" do
    w = CrymbleUIHost::Writer.new
    w.str("Hello")
    w.i32(0)
    w.u8(0xFF_u8)
    call(op("query", "measure_text"), w.to_slice.dup).should eq -1
    last_error.should eq "measure_text: a query answers a callback while it runs (a custom widget's measure or paint); none runs"
    w = CrymbleUIHost::Writer.new
    [0.0, 50.0, 0.0, 10.0, 80.0, 20.0].each { |v| w.f64(v) }
    w.u8(0xFF_u8)
    call(op("method", "BoxConstraints.constrain"), w.to_slice.dup).should eq 0
    call(op("command", "quit"), Bytes[0xFF]).should eq -1
    last_error.should eq "quit: a command needs a running app (it acts on the app whose action or command block runs)"
  end

  it "refuses a window without a display" do
    display = ENV["DISPLAY"]?
    ENV.delete("DISPLAY")
    cb = CSide.new.callbacks
    ABI.run(pointerof(cb)).should eq -1
    last_error.should eq "no display: DISPLAY is not set"
  ensure
    ENV["DISPLAY"] = display if display
  end
end

# The counters of one step, as the boundary's record gives them for the foreign arm: the custom widgets' measures and
# paints, crymbleui's widgets laid out and primitives drawn
private record Step, measures : Int64, paints : Int64, layouts : Int64, primitives : Int64

private def counters_of(h : Int32) : Step
  r = CrymbleUIHost::Reader.new(query(h, 7)[1])
  v = Array(Int64).new(13) { r.i64 }
  Step.new(v[2], v[3], v[8], v[9])
end

private def delta(a : Step, b : Step) : Step
  Step.new(b.measures - a.measures, b.paints - a.paints, b.layouts - a.layouts, b.primitives - a.primitives)
end

# The same for the Crystal twin's gauge (Twins::Gauge counts itself) in a Session
private def twin_counters(s : CrymbleUIHost::Session) : Step
  Step.new(Twins::Gauge.measures, Twins::Gauge.paints, CrymbleUI::Widget::Counters.full_layouts.to_i64,
    s.driver.renderer.primitive_count.to_i64)
end

private def gauge_data(level : Float64, size : Float64) : Bytes
  Twins::Answers.gauge(level, size).as(Array(Enc::V))[1].as(Bytes)
end

# A window with a multi-select combo_box whose summary is the function of slot 0
private def summarised(ui : Enc::Ui) : Nil
  ui.el("window", {"title" => "s", "width" => 400, "height" => 200} of String => Enc::V) do
    ui.el("combo_box", {"items" => ["a", "b", "c"] of Enc::V, "selected" => [0, 2] of Enc::V, "id" => "abc",
                        "summary" => 0} of String => Enc::V, action: ui.handler { |_r| })
  end
end

private def str_bytes(s : String) : Bytes
  CrymbleUIHost::Writer.new.tap(&.str(s)).to_slice.dup
end

# `summarised` with the window's on_closed (a hook) in front
private def hooked(ui : Enc::Ui) : Nil
  ui.el("window", {"title" => "s", "width" => 400, "height" => 200} of String => Enc::V) do
    ui.el("on_closed", action: 0xC000_0000_u32.to_i32!)
    ui.el("combo_box", {"items" => ["a", "b", "c"] of Enc::V, "selected" => [0, 2] of Enc::V, "id" => "abc",
                        "summary" => 0} of String => Enc::V, action: ui.handler { |_r| })
  end
end

# One multi-select box with a summary in a stack, its function the slot 0
private def one_box(ui : Enc::Ui) : Nil
  ui.el("window", {"title" => "one", "width" => 640, "height" => 600} of String => Enc::V) do
    ui.el("vstack", {"spacing" => 15.0} of String => Enc::V) do
      ui.el("combo_box", {"items" => ["a", "b", "c"] of Enc::V, "selected" => [0, 2] of Enc::V, "id" => "abc",
                          "width" => 280.0, "summary" => 0} of String => Enc::V, action: ui.handler { |_r| })
    end
  end
end

# `one_box` in Crystal: its summary proc counts the calls crymbleui makes
private class OneBoxTwin < CrymbleUI::App
  getter calls = 0

  def build : CrymbleUI::Widget
    window("one", 640, 600) do
      vstack(spacing: 15.0) do
        combo_box(items: ["a", "b", "c"], selected: Set{0, 2}, id: "abc", width: 280.0,
          summary: ->(_s : Set(Int32)) { @calls += 1; "two of three" }) { |_v| }
      end
    end
  end
end

# The functions' answers the host asked (the counters' sixteenth)
private def answers_asked(h : Int32) : Int64
  r = CrymbleUIHost::Reader.new(query(h, 7)[1])
  15.times { r.i64 }
  r.i64
end

describe "a function argument through the table" do
  it "is answered by the answer callback with its arguments; the answer shows" do
    pinned do
      side = CSide.new(Enc::Foreign(Twins::TodoState).new(Twins::TodoState.new) { |ui, _s| summarised(ui) })
      asked = [] of {UInt32, Bytes}
      side.answer_with = ->(slot : UInt32, args : Bytes) { asked << {slot, args.dup}; str_bytes("two of three") }
      h = start(side)
      h.should be > 0
      String.new(query(h, 6)[1]).should contain "two of three"
      asked.map(&.[0]).uniq.should eq [0_u32]
      asked.map(&.[1]).uniq.should eq [Bytes[2, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0]] # the set {0, 2}
      ABI.drop(h)
    end
  end

  it "a failed answer, one that does not decode, or no answer function poisons the app at its first layout" do
    pinned do
      failing = CSide.new(Enc::Foreign(Twins::TodoState).new(Twins::TodoState.new) { |ui, _s| summarised(ui) })
      start(failing).should eq -1
      last_error.should contain "the answer callback failed"
      CrymbleUIHost::Headless.live.should be_nil
      garbled = CSide.new(Enc::Foreign(Twins::TodoState).new(Twins::TodoState.new) { |ui, _s| summarised(ui) })
      garbled.answer_with = ->(_slot : UInt32, _args : Bytes) { Bytes[200, 0, 0, 0] }
      start(garbled).should eq -1
      last_error.should match /the answer of function slot 0: truncated/
      garbled.answers.should eq 1 # poisoned: asked no more
      absent = CSide.new(Enc::Foreign(Twins::TodoState).new(Twins::TodoState.new) { |ui, _s| summarised(ui) })
      absent.no_answer = true
      start(absent).should eq -1
      last_error.should contain "a function argument was placed, and the callbacks have no answer function"
    end
  end
end

describe "a function argument asked, and a hook" do
  it "is asked exactly as often as crymbleui calls a Crystal proc in its place: one box, three a rebuild and frame" do
    twin = OneBoxTwin.new
    ts = CrymbleUIHost::Session.new(twin)
    per_twin = Array.new(3) { n = twin.calls; ts.act(6, "", Bytes.empty); twin.calls - n }
    ts.close
    pinned do
      side = CSide.new(Enc::Foreign(Twins::TodoState).new(Twins::TodoState.new) { |ui, _s| one_box(ui) })
      side.answer_with = ->(_slot : UInt32, _args : Bytes) { str_bytes("two of three") }
      h = start(side)
      per = Array.new(3) { n = answers_asked(h); act(h, 6).should eq 0; answers_asked(h) - n }
      per.should eq per_twin.map(&.to_i64)
      per.should eq [3_i64, 3_i64, 3_i64] # MultiComboBox#shown_value: from its measure, its content width, its paint
      answers_asked(h).should eq side.answers # each ask one crossing
      ABI.drop(h)
    end
  end

  it "of an ended app calls nothing: a hook crymbleui still holds, or a function it still asks, raises" do
    pinned do
      side = CSide.new(Enc::Foreign(Twins::TodoState).new(Twins::TodoState.new) { |ui, _s| hooked(ui) })
      side.answer_with = ->(_slot : UInt32, _args : Bytes) { str_bytes("two of three") }
      h = start(side)
      (h > 0 ? "" : last_error).should eq ""
      headless = CrymbleUIHost::Headless.of(h)
      app = headless.app
      box = headless.session.driver.find("abc").not_nil!
      ABI.drop(h).should eq 0
      n = {side.events.size, side.answers}
      expect_raises(CrymbleUIHost::ForeignError, /the app ended: none of its callbacks is called \(the event callback was asked\)/) do
        app.handle_close_request
      end
      expect_raises(CrymbleUIHost::ForeignError, /the app ended: none of its callbacks is called \(the answer callback was asked\)/) do
        box.perform_measure(CrymbleUI::BoxConstraints.new)
      end
      {side.events.size, side.answers}.should eq n
    end
  end
end

describe "a custom widget" do
  it "is measured and painted by the foreign side, shows what its Crystal twin shows, and a click fires its action" do
    pixels = nil
    pinned do
      s = CrymbleUIHost::Session.new(Twins::Todo.new)
      pixels = s.pixels
      s.close
    end
    pinned do
      side = CSide.new
      h = start(side)
      {side.measures > 0, side.paints > 0}.should eq({true, true})
      query(h, 5)[1].should eq pixels
      act(h, 1, "g").should eq 0
      side.foreign.state.clicks.should eq [0.25]
      ABI.drop(h)
    end
  end

  # THE COUNTER TABLE: each step on the foreign arm (the gauge answered behind the C callbacks) and on the Crystal
  # twin (Twins::Gauge, a reactive property per field), by a live write of the widget's data (crymbleui's own
  # reactivity, no build) and by a rebuild (the state changed, the build replayed and reconciled)
  it "repaints alone on a value change, costs nothing on an equal one, lays out again on a size change" do
    whats = ["live, value 0.25 -> 0.5", "live, value 0.5 -> 0.5", "live, size 1.0 -> 1.5", "rebuild, value 0.5 -> 0.75",
             "rebuild, value 0.75 -> 0.75", "rebuild, size 1.5 -> 2.0"]
    foreign = [] of Step
    crystal = [] of Step
    pixels = nil
    pinned do # the foreign arm: each step's counters from the boundary's record
      side = CSide.new
      h = start(side)
      d = CrymbleUIHost::Headless.of(h).session.driver
      w = -> { d.find("g").as(CrymbleUIHost::ForeignWidget) }
      st = side.foreign.state
      [-> { w.call.write_live(gauge_data(0.5, 1.0)); d.settle },
       -> { w.call.write_live(gauge_data(0.5, 1.0)); d.settle },
       -> { w.call.write_live(gauge_data(0.5, 1.5)); d.settle },
       -> { st.level = 0.75; st.gauge_size = 1.5; act(h, 6); nil },
       -> { act(h, 6); nil },
       -> { st.gauge_size = 2.0; act(h, 6); nil }].each do |f|
        a = counters_of(h)
        f.call
        foreign << delta(a, counters_of(h))
      end
      pixels = query(h, 5)[1]
      ABI.drop(h)
    end
    pinned do # the Crystal twin's arm, the same steps
      twin = Twins::Todo.new
      s = CrymbleUIHost::Session.new(twin)
      d = s.driver
      w = -> { d.find("g").as(Twins::Gauge) }
      st = twin.s
      [-> { w.call.value = 0.5; d.settle },
       -> { w.call.value = 0.5; d.settle },
       -> { w.call.size = 1.5; d.settle },
       -> { st.level = 0.75; st.gauge_size = 1.5; s.act(6, "", Bytes.empty) },
       -> { s.act(6, "", Bytes.empty) },
       -> { st.gauge_size = 2.0; s.act(6, "", Bytes.empty) }].each do |f|
        a = twin_counters(s)
        f.call
        crystal << delta(a, twin_counters(s))
      end
      s.pixels.should eq pixels
      s.close
    end
    rows = whats.zip(foreign, crystal)
    rows.each { |(what, f, c)| puts "[counters] #{what.ljust(28)} foreign #{f}\n[counters] #{"".ljust(28)} crystal #{c}" }
    lv, le, ls, rv, re, rs = foreign
    # THE LIVE PATH. A value change: the gauge painted once, its primitives drawn, nothing laid out; the measure is
    # asked again (one data property feeds both: crymbleui cannot tell a paint-only change), the Crystal twin's not
    {lv.paints, lv.layouts, lv.measures, lv.primitives > 0}.should eq({1, 0, 1, true})
    crystal[0].should eq Step.new(0, 1, 0, lv.primitives)
    # an equal value is no write: nothing at all, on both arms
    {le, crystal[1]}.should eq({Step.new(0, 0, 0, 0), Step.new(0, 0, 0, 0)})
    # a size change: measured, laid out again (the gauge and its ancestors), painted once
    {ls.paints, ls.layouts > 0}.should eq({1, true})
    ls.should eq crystal[2]
    # THE REBUILD PATH: what crymbleui does for a fresh widget of a rebuild - measured, laid out, painted - is the same
    # on both arms; what it draws: the gauge's primitives on a change, none on an equal value
    {rv, re, rs}.should eq({crystal[3], crystal[4], crystal[5]})
    {rv.primitives, re.primitives, rs.primitives}.should eq({lv.primitives, 0, lv.primitives})
  end

  # The host keeps a custom widget's data past the build that wrote it, so it copies it off the build's bytes: here
  # the foreign side answers the build and every paint list from one buffer, overwritten whole each time
  it "keeps its data as the build wrote it, though the foreign side reuses the buffer of the build's bytes" do
    pinned do
      side = CSide.new
      side.one_buffer = true
      h = start(side) # the build into the buffer, then the gauge's paint list over it
      painted = side.painted_data
      w = CrymbleUIHost::Headless.of(h).session.driver.find("g").as(CrymbleUIHost::ForeignWidget)
      # crymbleui lays the widget out again and repaints it later (new constraints, a repaint of its layer): the
      # foreign side is handed the data its build wrote
      w.perform_measure(CrymbleUI::BoxConstraints.new(0, 300, 0, 300))
      w.to_primitives(CrymbleUI::Rect.new(0, 0, 100, 16))
      want = gauge_data(0.25, 1.0)
      {painted, side.measured_data, side.painted_data}.should eq({want, want, want})
      ABI.drop(h)
    end
  end

  it "a failed measure or paint poisons the app: the act answers 1, no callback of it runs again" do
    {"measure", "paint"}.each do |what|
      pinned do
        side = CSide.new
        h = start(side)
        side.fail_measure = what == "measure"
        side.fail_paint = what == "paint"
        side.foreign.state.gauge_size = 1.5 # the gauge measures and paints again
        act(h, 6).should eq 1
        last_error.should contain "the #{what} callback failed"
        n = {side.measures, side.paints, side.builds_asked}
        act(h, 6).should eq -1
        last_error.should contain "the app failed before"
        {side.measures, side.paints, side.builds_asked}.should eq n
        ABI.drop(h).should eq 0
      end
    end
  end

  it "a paint list the replay refuses poisons the app, naming the byte" do
    pinned do
      side = CSide.new
      h = start(side)
      side.paint_list = Bytes[0xFF, 0x7F] # no paint op 32767
      side.foreign.state.level = 0.5
      act(h, 6).should eq 1
      last_error.should match /no paint op 32767 .*\(at byte 2 of 2\)/
      act(h, 6).should eq -1
      ABI.drop(h)
    end
  end

  it "of an ended app calls nothing: its widget measured or painted after the drop raises, the foreign side untouched" do
    pinned do
      side = CSide.new
      h = start(side)
      w = CrymbleUIHost::Headless.of(h).session.driver.find("g").as(CrymbleUIHost::ForeignWidget)
      ABI.drop(h).should eq 0
      n = {side.measures, side.paints}
      expect_raises(CrymbleUIHost::ForeignError, /the app ended: none of its callbacks is called \(the measure callback was asked\)/) do
        w.perform_measure(CrymbleUI::BoxConstraints.new)
      end
      expect_raises(CrymbleUIHost::ForeignError, /the app ended.*the paint callback/) do
        w.to_primitives(CrymbleUI::Rect.new(0, 0, 10, 10))
      end
      {side.measures, side.paints}.should eq n
    end
  end

  it "placed by a foreign side without a measure function poisons the app at its first layout" do
    pinned do
      side = CSide.new
      cb = side.callbacks
      cb.measure = Pointer(Void).null
      ABI.start(pointerof(cb)).should eq -1
      last_error.should eq "a custom widget was placed, and the callbacks have no measure function"
      CrymbleUIHost::Headless.live.should be_nil
    end
  end

  it "asks queries back from its measure: measure_text answers there, the app's calls counted" do
    pinned do
      side = CSide.new
      size = nil
      h = start(side)
      host = CrymbleUIHost::Headless.of(h).host
      side.during_measure = -> do
        w = CrymbleUIHost::Writer.new
        w.str("Hello")
        w.i32(0)
        w.u8(0xFF_u8)
        p = Pointer(UInt8).null
        n = LibC::SizeT.new(0)
        ABI.call(op("query", "measure_text").to_u32, w.to_slice.to_unsafe, LibC::SizeT.new(w.to_slice.size), pointerof(p), pointerof(n)).should eq 0
        r = CrymbleUIHost::Reader.new(Bytes.new(p, n))
        size = {r.f64, r.f64}
        nil
      end
      calls = host.calls.count
      measures = side.measures
      side.foreign.state.gauge_size = 1.5
      act(h, 6).should eq 0
      want = CrymbleUI::Widget.measure_text("Hello", CrymbleUI::FontSizing.calculate_size(0))
      size.should eq({want.width, want.height})
      (side.measures - measures).should be > 0
      (host.calls.count - calls).should eq(side.measures - measures) # one call a measure
      ABI.drop(h)
    end
  end
end
