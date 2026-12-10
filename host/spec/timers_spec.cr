require "./spec_helper"
require "./boundary_spec" # CSide: a foreign side written in Crystal behind the C callbacks

# REPEATING TIMERS AND THE CLOCK, as the foreign side asks them through the table's `call`: `every` answers a Timer
# (under a handle of the host's own), crymbleui's own `Timer#cancel` stops it, `local_time` reads crymbleui's clock - in a headless
# session a held local wall time that only `advance` moves.
private alias ABI = CrymbleUIHost::ABI

private def start(side : CSide) : Int32
  cb = side.callbacks
  ABI.start(pointerof(cb))
end

private def act(h : Int32, code : Int32, target = "", arg = Bytes.empty) : Int32
  ABI.act(h, code.to_u32, target.to_unsafe, LibC::SizeT.new(target.bytesize), arg.to_unsafe, LibC::SizeT.new(arg.size))
end

private def advance(h : Int32, seconds : Float64) : Int32
  act(h, 5, "", CrymbleUIHost::Session.f64_bytes(seconds))
end

# A call's answer code and its bytes
private def call(op : Int32, args : Bytes) : {Int32, Bytes}
  p = Pointer(UInt8).null
  n = LibC::SizeT.new(0)
  rc = ABI.call(op.to_u32, args.to_unsafe, LibC::SizeT.new(args.size), pointerof(p), pointerof(n))
  {rc, rc < 0 ? Bytes.empty : Bytes.new(p, n).dup}
end

private def last_error : String
  p = Pointer(UInt8).null
  n = LibC::SizeT.new(0)
  ABI.last_error(pointerof(p), pointerof(n))
  String.new(p, n)
end

private def pinned(&block : -> Nil) : Nil
  CrymbleUI.on_gui_thread do
    block.call
  ensure
    CrymbleUIHost::Headless.live.try(&.finish)
  end
end

private def op(set : String, name : String) : Int32
  Enc.dump.op(set, name).first.op
end

# `every(interval) { slot }` as the foreign side writes it: the interval, then the block's slot at the parameter count
private def every_args(interval : Time::Span, slot : UInt32) : Bytes
  w = CrymbleUIHost::Writer.new
  w.i64(interval.total_nanoseconds.to_i64)
  w.u8(1_u8)
  w.u32(slot)
  w.u8(0xFF_u8)
  w.to_slice.dup
end

# A Timer method's arguments: the receiver, a timer (its u32)
private def timer_args(id : UInt32) : Bytes
  Bytes[0, 0, 0, 0, 0xFF].tap { |b| IO::ByteFormat::LittleEndian.encode(id, b[0, 4]) }
end

private def str_args(s : String) : Bytes
  w = CrymbleUIHost::Writer.new
  w.str(s)
  w.u8(0xFF_u8)
  w.to_slice.dup
end

private def u32(b : Bytes) : UInt32
  IO::ByteFormat::LittleEndian.decode(UInt32, b)
end

private def str(b : Bytes) : String
  CrymbleUIHost::Reader.new(b).str
end

# Something else a Timer might hold that has a `cancel` of its own
class StandInTask
  def cancel : Nil
  end
end

# A Timer as crymbleui might grow it: defs that end it (as its `cancel`, and in a longer body) and defs that do not (one
# that reads, one that cancels a field that is not the scheduler)
struct StandInTimer # not private, and before its use: `ends_timer?` resolves it where it expands
  @task = StandInTask.new

  def initialize(@scheduler : CrymbleUI::Scheduler, @id : Int32)
  end

  def cancel : Nil
    @scheduler.cancel(@id)
  end

  def stop : Nil
    @id.to_s
    @scheduler.cancel(@id)
  end

  def active? : Bool
    @scheduler.pending_count > 0
  end

  def restart : Nil
    @task.cancel
  end
end

# What `ends_timer?` answers for each def of `type`, asked where the host asks it: inside a def (the macro reads the
# type's fields, which Crystal knows there only)
private def ends_timer_defs(type : T.class) forall T
  ends = {} of String => Bool
  {% for m in T.methods %}
    ends[{{m.name.stringify}}] = CrymbleUIHost.ends_timer?({{T}}, {{m.name.stringify}})
  {% end %}
  ends
end

describe "repeating timers" do
  it "are in the dump: every answers a timer, Timer's own defs are its methods, local_time a query" do
    dump = CrymbleUIHost::Vocabulary.dump
    dump.should match /^call command \d+ every cb\(\) timer\n  arg interval span req\n/m
    dump.should match /^call method \d+ Timer\.cancel none nil\n  arg self timer req\n/m
    dump.should match /^call query \d+ local_time none str\n  arg format str req\n/m
    dump.should match /^call command \d+ after cb\(\) nil\n/m # the block that fires once answers nothing
  end

  it "checks a timer as a u32: the handle the app answered it under" do
    r = CrymbleUIHost::Reader.new(Bytes[5, 0, 0, 0])
    CrymbleUIHost::Wire.check(r, CrymbleUI::Timer)
    r.done?.should be_true
    expect_raises(CrymbleUIHost::Refusal, /truncated|bytes/) { CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(Bytes[5, 0]), CrymbleUI::Timer) }
  end

  it "every fires its block at each interval until crymbleui's Timer#cancel stops it" do
    pinned do
      side = CSide.new
      fired = 0
      slot = side.foreign.command_slot { |_r| fired += 1 }.to_u32!
      answers = [] of {Int32, Bytes}
      side.on_start = -> { answers << call(op("command", "every"), every_args(400.milliseconds, slot)); nil }
      h = start(side)
      answers.size.should eq 1
      answers[0][0].should eq 0
      id = u32(answers[0][1])
      answers[0][1].size.should eq 4
      3.times { advance(h, 0.4).should eq 0 }
      fired.should eq 3
      advance(h, 1.2).should eq 0 # one pass: a timer that fell behind skips its missed ticks, as in Crystal
      fired.should eq 4
      side.during_event = -> { answers << call(op("method", "Timer.cancel"), timer_args(id)); nil }
      act(h, 1, "inc").should eq 0
      answers.last[0].should eq 0
      side.during_event = nil
      advance(h, 0.4).should eq 0
      advance(h, 2.0).should eq 0
      fired.should eq 4 # (crymbleui's own timers - a click's focus flash - make the scheduler's count no measure here)
    end
  end

  it "a block that cancels its own timer runs to its end and is not run again" do
    pinned do
      side = CSide.new
      log = [] of String
      id = 0_u32
      slot = side.foreign.command_slot do |_r|
        log << "start"
        call(op("method", "Timer.cancel"), timer_args(id))[0].should eq 0
        log << "end"
      end.to_u32!
      side.on_start = -> { id = u32(call(op("command", "every"), every_args(1.second, slot))[1]); nil }
      h = start(side)
      advance(h, 1.0).should eq 0
      advance(h, 1.0).should eq 0
      log.should eq %w[start end]
    end
  end

  it "a drop cancels the app's repeating timers at once: none calls the ended app" do
    pinned do
      side = CSide.new
      fired = 0
      slot = side.foreign.command_slot { |_r| fired += 1 }.to_u32!
      side.on_start = -> { call(op("command", "every"), every_args(1.second, slot)); nil }
      h = start(side)
      advance(h, 1.0).should eq 0
      fired.should eq 1
      scheduler = CrymbleUI::Widget.scheduler
      ours = scheduler.pending_count
      ABI.drop(h).should eq 0
      scheduler.pending_count.should eq ours - 1
      # the drop let the clock go (a spec build's stands at its epoch then, before the session's held instant): an hour
      # on is past the timer's next tick
      CrymbleUI::Clock.advance(1.hour)
      scheduler.run_expired_timers # no raise: the ended host is not asked
      fired.should eq 1
    end
  end

  it "every answers a handle of the host's own, and a handle the app did not answer (an ended app's) stops nothing" do
    old = 0_u32
    pinned do
      gone = CSide.new
      slot = gone.foreign.command_slot { |_r| }.to_u32!
      gone.on_start = -> { old = u32(call(op("command", "every"), every_args(400.milliseconds, slot))[1]); nil }
      ABI.drop(start(gone)).should eq 0
    end
    pinned do
      side = CSide.new
      fired = 0
      slot = side.foreign.command_slot { |_r| fired += 1 }.to_u32!
      mine = 0_u32
      side.on_start = -> { mine = u32(call(op("command", "every"), every_args(400.milliseconds, slot))[1]); nil }
      h = start(side)
      rcs = [] of Int32
      errors = [] of String
      side.during_event = -> do
        rcs << call(op("method", "Timer.cancel"), timer_args(old))[0]
        errors << last_error
        nil
      end
      act(h, 1, "inc").should eq 0
      side.during_event = nil
      3.times { advance(h, 0.4).should eq 0 }
      fired.should eq 3 # the live app's timer runs on
      rcs.should eq [-1]
      errors.should eq ["Timer.cancel: no timer #{old} of this app (cancelled before, or another app's)"]
      mine.should_not eq old # each app's timers under handles of their own (crymbleui's ids restart in each scheduler)
      # its own handle stops it, once: the handle is gone with its timer
      side.during_event = -> { rcs << call(op("method", "Timer.cancel"), timer_args(mine))[0]; nil }
      act(h, 1, "inc").should eq 0
      act(h, 1, "inc").should eq 0
      advance(h, 0.4).should eq 0
      fired.should eq 3
      rcs.should eq [-1, 0, -1]
    end
  end

  it "a start that fails cancels the timers its start asked for" do
    pinned do
      side = CSide.new
      slot = side.foreign.command_slot { |_r| }.to_u32!
      scheduler = nil.as(CrymbleUI::Scheduler?)
      before = -1
      side.on_start = -> do
        scheduler = s = CrymbleUI::Widget.scheduler
        before = s.pending_count
        call(op("command", "every"), every_args(1.second, slot))[0].should eq 0
        side.fail_build = true # the start's rebuild fails: so does the start
        nil
      end
      side.start_rebuilds = true
      start(side).should eq -1
      scheduler.not_nil!.pending_count.should eq before
    end
  end

  # Which of Timer's defs ends the timer it is called on (its handle then taken out: it crosses back no more) is read
  # from the def: it calls `cancel` on a field whose declared type is crymbleui's scheduler. A def crymbleui adds that
  # ends nothing (one that reads, one that cancels something else) keeps the handle
  it "derives from a Timer def's body whether it ends the timer" do
    ends_timer_defs(CrymbleUI::Timer)["cancel"].should be_true
    ends_timer_defs(StandInTimer).should eq({
      "initialize" => false, "cancel" => true, "stop" => true, "active?" => false, "restart" => false,
    })
  end
end

describe "the clock the app reads" do
  it "local_time is refused outside a callback" do
    call(op("query", "local_time"), str_args("%H:%M:%S"))[0].should eq -1
    last_error.should contain "local_time: a query answers a callback"
  end

  it "headless, answers a held local wall time, 2000-01-15 12:00:00, that only crymbleui's clock moves, in any zone" do
    zone = Time::Location.local
    begin
      %w[Europe/Berlin Asia/Tokyo America/New_York UTC].each do |name|
        Time::Location.local = Time::Location.load(name)
        pinned do
          side = CSide.new
          times = [] of String
          side.during_event = -> { times << str(call(op("query", "local_time"), str_args("%Y-%m-%d %H:%M:%S.%L"))[1]); nil }
          h = start(side)
          act(h, 1, "inc").should eq 0
          advance(h, 1.5).should eq 0
          act(h, 1, "inc").should eq 0
          advance(h, 3600.0).should eq 0
          act(h, 1, "inc").should eq 0
          # each click steps crymbleui's clock past the double-click time first (the testing Driver), as it does the
          # original's
          step = CrymbleUI::Testing::Driver::DOUBLE_CLICK_STEP
          at = ->(s : Time::Span) { (Time.local(2000, 1, 15, 12, 0, 0) + s).to_s("%Y-%m-%d %H:%M:%S.%L") }
          times.should eq [at.call(step), at.call(step * 2 + 1.5.seconds), at.call(step * 3 + 3601.5.seconds)]
          times.first.should start_with "2000-01-15 12:00:00." # the same digits in every zone
        end
      end
    ensure
      Time::Location.local = zone
    end
  end

  it "the session's local time: none without a session, the epoch at its start, moved by crymbleui's clock" do
    CrymbleUIHost::Session.local_now.should be_nil
    CrymbleUIHost::Session.local_epoch.should eq Time.local(2000, 1, 15, 12, 0, 0)
    pinned do
      h = start(CSide.new)
      CrymbleUIHost::Session.local_now.should eq Time.local(2000, 1, 15, 12, 0, 0)
      advance(h, 2.0).should eq 0
      CrymbleUIHost::Session.local_now.should eq Time.local(2000, 1, 15, 12, 0, 2)
    end
    CrymbleUIHost::Session.local_now.should be_nil
  end
end
