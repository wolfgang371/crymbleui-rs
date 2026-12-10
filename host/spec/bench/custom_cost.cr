# THE COST OF A CUSTOM WIDGET, the Crystal twin's arm (the Rust arm: rust/ports/examples/custom_cost.rs): instructions
# (minus far transfers) on the pinned GUI thread in one measure and one paint of the todo app's gauge and of the badge,
# as crymbleui calls them on a rebuild that changes them, each widget written in Crystal (spec/twins/custom.cr, which
# counts itself while `Twins.counters` is set); beside it what the Crystal side of one query costs (crymbleui's
# measure_text, BoxConstraints#constrain called directly) and what one counters measurement itself costs (it is in
# every sample, both arms). Run it under `setarch -R`; build it debug and with `--release`.
require "../spec_helper"
require "../twins/badges"

N = (ENV["N"]? || "15").to_i

def stats(xs : Array(Int64)) : String
  s = xs.sort
  "min #{s.first}  median #{s[s.size // 2]}  max #{s.last}"
end

# Per rebuild after two warm-ups: the instructions in the widget's measures and paints, per call
def per_call(n : Int32, rebuild : Int32 -> Nil, counts : -> {Int64, Int64, Int64, Int64}) : {Array(Int64), Array(Int64)}
  m = [] of Int64
  p = [] of Int64
  (n + 2).times do |i|
    a = counts.call
    rebuild.call(i)
    b = counts.call
    next if i < 2
    m << (b[2] - a[2]) // (b[0] - a[0]) if b[0] > a[0]
    p << (b[3] - a[3]) // (b[1] - a[1]) if b[1] > a[1]
  end
  {m, p}
end

CrymbleUI.on_gui_thread do
  c = CrymbleUI::Testing::PerfCounters.open
  raise "perf counters did not open" unless c.open?
  twin = Twins::Todo.new
  s = CrymbleUIHost::Session.new(twin)
  Twins.counters = c
  g = per_call(N, ->(i : Int32) { twin.s.level = 0.1 + 0.05 * (i % 10); s.act(6, "", Bytes.empty) },
    -> { {Twins::Gauge.measures, Twins::Gauge.paints, Twins::Gauge.measure_instructions, Twins::Gauge.paint_instructions} })
  Twins.counters = nil
  s.close
  badges = Twins::Badges.new
  s = CrymbleUIHost::Session.new(badges)
  Twins.counters = c
  b = per_call(N, ->(i : Int32) { badges.unread = 3 + i; s.act(6, "", Bytes.empty) },
    -> { {Twins::Badge.measures, Twins::Badge.paints, Twins::Badge.measure_instructions, Twins::Badge.paint_instructions} })
  Twins.counters = nil
  k = 1000
  text = (0...N).map { c.measure { k.times { CrymbleUI::Widget.measure_text("12 unread", CrymbleUI::FontSizing.calculate_size(0)) } }.exact_instructions // k }
  bc = CrymbleUI::BoxConstraints.new(0.0, 50.0, 0.0, 10.0)
  constrain = (0...N).map { c.measure { k.times { bc = CrymbleUI::BoxConstraints.new(0.0, bc.max_width, 0.0, 10.0); bc.constrain(CrymbleUI::Size.new(80.0, 4.0)) } }.exact_instructions // k }
  empty = (0...N).map { c.measure { }.exact_instructions }
  s.close
  c.close
  puts "the Crystal twins (#{{{ flag?(:release) ? "release" : "debug" }}}), #{N} rebuilds each, instructions per call:"
  puts "  gauge measure                 #{stats(g[0])}"
  puts "  gauge paint                   #{stats(g[1])}"
  puts "  badge measure                 #{stats(b[0])}"
  puts "  badge paint                   #{stats(b[1])}"
  puts "  measure_text (cached), direct #{stats(text)}"
  puts "  BoxConstraints#constrain      #{stats(constrain)}"
  puts "  one counters measurement      #{stats(empty)}"
end
