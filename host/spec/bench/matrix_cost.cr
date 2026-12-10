# THE COST OF A MATRIX, the Crystal twin's arm (the Rust arm: rust/ports/examples/matrix_cost.rs): instructions on the
# pinned GUI thread of Twins::Prices (spec/twins/matrix.cr, a crymbleui adapter of 10,000 x 100 text cells) in the same
# Session and steps: the first frame (the session's start, as the headless app's counters see it), an idle
# frame, a row's scroll, a page's scroll, a rebuild of an unchanged state; and the app's own share of a cell, Crystal's
# `"%.2f" %` of a number (the port formats with Rust's `format!`). Run it under `setarch -R`, pinned; build it
# with `--release`.
require "../spec_helper"
require "../twins/matrix"

N = (ENV["N"]? || "20").to_i

def stats(xs : Array(Int64)) : String
  s = xs.sort
  "min #{s.first}  median #{s[s.size // 2]}  max #{s.last}"
end

CrymbleUI.on_gui_thread do
  c = CrymbleUI::Testing::PerfCounters.open
  raise "perf counters did not open" unless c.open?
  app = Twins::Prices.new
  started = nil
  first = c.measure { started = CrymbleUIHost::Session.new(app) }.exact_instructions
  s = started.not_nil!
  s.text_log
  f64 = ->(v : Float64) { CrymbleUIHost::Session.f64_bytes(v) }
  steps = {
    "idle frame"      => -> { s.act(5, "", f64.call(0.016)) },
    "scroll one row"  => -> { s.act(3, "prices", f64.call(-1.0)) },
    "scroll one page" => -> { s.act(3, "prices", f64.call(-27.0)) },
    "rebuild"         => -> { s.act(6, "", Bytes.empty) },
  }
  puts "the Crystal twin (prices, #{{{ flag?(:release) ? "release" : "debug" }}}, #{N} samples a step), instructions per step:"
  puts "  #{"first frame".ljust(16)} #{first}"
  steps.each do |name, f|
    xs = [] of Int64
    (N + 2).times do |i|
      x = c.measure { f.call }.exact_instructions
      s.text_log
      xs << x if i >= 2
    end
    puts "  #{name.ljust(16)} #{stats(xs)}"
  end
  k = 100_000
  len = 0
  fmt = c.measure { k.times { |i| len += ("%.2f" % (i / 100.0 + 0.25)).bytesize } }.exact_instructions
  puts "  #{"format %.2f".ljust(16)} #{fmt // k} per number (#{len} bytes)"
  s.close
  c.close
end
