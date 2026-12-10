# THE TOY: the Crystal runtime under a foreign `main`, and nothing else (no crymbleui, no SFML). The same shape as the
# host's static entry: compiled with -Dwithout_main --cross-compile into one object, which a Rust program links
# statically and calls once. The runtime starts through `Crystal.main` (its path for a custom main).
#
# Each check prints one line, `toy: <check> ok` or `toy: <check> FAILED: <why>`, and is flushed at once (so the lines
# stay in order with what Rust prints). toy_main_v1 returns 42 (the callback's answer to 41) when every check passed,
# -<number of the first failed check> otherwise, and -99 when Crystal.main itself reports an unhandled exception.

fun toy_main_v1(argc : Int32, argv : UInt8**, callback : Void*, data : Void*) : Int32
  result = -100
  status = Crystal.main do
    Crystal.main_user_code(argc, argv)
    result = Toy.run(Proc(Int32, Void*, Int32).new(callback, Pointer(Void).null), data)
  end
  status != 0 ? -99 : result
end

module Toy
  class Planned < Exception
  end

  TARGET = {{ flag?(:msvc) ? "msvc" : flag?(:win32) ? "win32, not msvc" : "not windows" }}
  LINK   = {{ flag?(:static) ? "--static" : "not --static" }}

  def self.say(line : String) : Nil
    STDOUT.puts "toy: #{line}"
    STDOUT.flush
  end

  def self.run(callback : Proc(Int32, Void*, Int32), data : Void*) : Int32
    say "runtime up: Crystal #{Crystal::VERSION}, #{TARGET}, #{LINK}"
    main_thread = Thread.current
    checks = [
      {"allocate and GC.collect", -> { churn }},
      {"raise and rescue", -> { raise_and_rescue }},
      {"fiber and channel", -> { fiber_and_channel }},
    ]
    checks.each_with_index do |(name, check), i|
      if why = check.call
        say "#{name} FAILED: #{why}"
        return -(i + 1)
      end
      say "#{name} ok"
    end
    answer = -1
    where = "the calling thread"
    {% if Fiber.has_constant?("ExecutionContext") %}
      # as crymbleui runs every call: on a thread of its own (an Isolated context), the caller waiting
      where = "an Isolated context"
      why = nil
      Fiber::ExecutionContext::Isolated.new("toy-gui") do
        why = "the Isolated context runs on the calling thread" if Thread.current.same?(main_thread)
        why ||= churn
        answer = callback.call(41, data)
      end.wait
      if why
        say "#{where} FAILED: #{why}"
        return -4
      end
      say "#{where}: allocate, GC.collect ok"
    {% else %}
      answer = callback.call(41, data)
    {% end %}
    if answer != 42
      say "callback into Rust from #{where} FAILED: answered #{answer}, not 42"
      return -5
    end
    say "callback into Rust from #{where} ok (answered 42)"
    say "heap #{GC.stats.heap_size} bytes"
    answer
  end

  # nil = passed, else why not
  def self.churn : String?
    kept = Array(Array(String)).new
    2000.times do |i|
      row = Array.new(i % 50 + 1) { |j| "s#{i}-#{j}" }
      kept << row if i.even?
    end
    GC.collect
    1000.times { |n| Array.new(100) { |j| j.to_s * 3 } }
    GC.collect
    expected = (0...2000).step(2).sum { |i| i % 50 + 1 }
    count = kept.sum(&.size)
    return "#{count} strings kept, expected #{expected}" unless count == expected
    return "kept[999][3] is #{kept[999][3]}" unless kept[999][3] == "s1998-3"
    nil
  end

  def self.raise_and_rescue : String?
    ensured = false
    message = begin
      deep(5) { ensured = true }
      "nothing raised"
    rescue ex : Planned
      ex.message
    end
    return "rescued #{message.inspect}" unless message == "planned at depth 0"
    return "the ensure did not run" unless ensured
    nil
  end

  def self.deep(n : Int32, &on_unwind : ->) : Nil
    if n == 0
      raise Planned.new("planned at depth 0")
    end
    begin
      deep(n - 1, &on_unwind)
    ensure
      on_unwind.call if n == 5
    end
  end

  def self.fiber_and_channel : String?
    channel = Channel(Int32).new
    spawn { 3.times { |i| channel.send(i * 7) } }
    got = Array.new(3) { channel.receive }
    sleep 1.millisecond
    got == [0, 7, 14] ? nil : "received #{got}"
  end
end
