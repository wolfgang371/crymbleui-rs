# THE COST OF A REPLAY against the direct DSL build, in counters (instructions - far transfers, and the bytes asked
# of the GC, on the GUI thread): the todo tree and the 2,000-widget tree, each as `build` alone (GenApp#build: check
# and replay of a stream encoded once, against the twin's DSL build) and as `rebuild + frame` (request a rebuild and
# settle a Driver), arms interleaved. Run it under `setarch -R`; build it debug and with `--release`.
require "../spec_helper"
require "crymble-ui/testing/perf_counters"

# The foreign side of a measurement: one encoded build, returned as it is (the encoding is the Rust side's cost)
class Fixed < CrymbleUIHost::Foreign
  include Twins::Answering

  def initialize(@bytes : Bytes)
  end

  def build_bytes : Bytes
    @bytes
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    true
  end
end

N = (ENV["N"]? || "15").to_i

def stats(xs : Array(Int64)) : String
  s = xs.sort
  "min #{s.first}  median #{s[s.size // 2]}  max #{s.last}"
end

CrymbleUI.on_gui_thread do
  c = CrymbleUI::Testing::PerfCounters.open
  raise "perf counters did not open" unless c.open?
  {
    {"todo", -> { Twins::Todo.new.as(CrymbleUI::App) }, -> { ui = Enc::Ui.new; Twins.todo_build(ui, Twins::TodoState.new); ui.bytes.dup }, 420, 400},
    {"large (2,000 widgets)", -> { Twins::Large.new.as(CrymbleUI::App) }, -> { ui = Enc::Ui.new; Twins.large_build(ui, Twins::LargeState.new); ui.bytes.dup }, 800, 600},
  }.each do |(name, twin, encode, w, h)|
    bytes = encode.call
    direct = twin.call
    replay = CrymbleUIHost::GenApp.new(Fixed.new(bytes))
    dd = CrymbleUI::Testing::Driver.new(direct, w, h)
    dr = CrymbleUI::Testing::Driver.new(replay, w, h)
    samples = {"direct build" => [] of Int64, "replay build" => [] of Int64, "  of it: the check" => [] of Int64,
               "direct rebuild+frame" => [] of Int64, "replay rebuild+frame" => [] of Int64}
    bytes_of = {} of String => Array(Int64)
    samples.each_key { |k| bytes_of[k] = [] of Int64 }
    (N + 2).times do |i|
      {% for arm in [{"direct", "direct", "dd"}, {"replay", "replay", "dr"}] %}
        s = c.measure { CrymbleUI::LiveApps.building { {{arm[1].id}}.build } }
        if i >= 2 # two warm-up rounds
          samples[{{arm[0]}} + " build"] << s.exact_instructions
          bytes_of[{{arm[0]}} + " build"] << s.gc_bytes
        end
        s = c.measure { {{arm[1].id}}.request_rebuild; {{arm[2].id}}.settle }
        if i >= 2
          samples[{{arm[0]}} + " rebuild+frame"] << s.exact_instructions
          bytes_of[{{arm[0]}} + " rebuild+frame"] << s.gc_bytes
        end
      {% end %}
      s = c.measure { r = CrymbleUIHost::Reader.new(bytes); replay.check_element(r.u16.to_i32, r, 0) }
      if i >= 2
        samples["  of it: the check"] << s.exact_instructions
        bytes_of["  of it: the check"] << s.gc_bytes
      end
    end
    puts "#{name}: stream #{bytes.size} bytes, #{N} samples per arm, interleaved"
    samples.each { |k, v| puts "  #{k.ljust(22)} instructions #{stats(v)}   gc bytes #{stats(bytes_of[k])}" }
  end
  c.close
end
