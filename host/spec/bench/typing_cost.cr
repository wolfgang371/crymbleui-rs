# THE TYPING COST, the Crystal twin's arms (rust/ports/examples/typing_cost.rs): one keystroke into a text input of a
# form of 40 rows, in instructions the GUI thread retires, the input bound to a Source the app keeps against one whose
# block writes the state and rebuilds. A keystroke is a click then the character, less a click alone, as the Rust arms
# measure it. Run each arm in its own process under `setarch -R`, pinned, interleaved.
#
#   ARM=source|block N=101 crystal run spec/bench/typing_cost.cr
require "../spec_helper"
require "crymble-ui/testing/perf_counters"

class TypingTwin < CrymbleUI::App
  getter name = ""
  getter src = CrymbleUI::Source(String).new("")

  def initialize(@bound : Bool)
  end

  def build : CrymbleUI::Widget
    window("Typing", 420, 900) do
      vstack(id: "main", spacing: 2) do
        if @bound
          text_input(bind: @src, id: "name", width: 300)
        else
          text_input(value: @name, id: "name", width: 300) { |v| @name = v; request_rebuild }
        end
        40.times do |i|
          hstack(id: "row_#{i}") do
            text("Row #{i}")
            button("x") { }
          end
        end
      end
    end
  end
end

def stats(xs : Array(Int64)) : String
  s = xs.sort
  "min #{s.first}  median #{s[s.size // 2]}  max #{s.last}"
end

arm = ENV["ARM"]? || "source"
n = (ENV["N"]? || "101").to_i
CrymbleUI.on_gui_thread do
  c = CrymbleUI::Testing::PerfCounters.open
  raise "perf counters did not open" unless c.open?
  app = TypingTwin.new(arm == "source")
  d = CrymbleUI::Testing::Driver.new(app, 420, 900)
  keys = [] of Int64
  (n + 2).times do |i|
    click = c.measure { d.click("name") }
    key = c.measure { d.type("name", "x") }
    keys << key.exact_instructions - click.exact_instructions if i >= 2
  end
  value = arm == "source" ? app.src.get : app.name
  raise "every keystroke wrote: #{value.size}" unless value.size == n + 2
  puts "typing twin (#{arm}): #{n} samples"
  puts "  one keystroke    instructions #{stats(keys)}"
  c.close
end
