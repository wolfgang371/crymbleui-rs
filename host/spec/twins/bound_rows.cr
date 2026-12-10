# The Crystal twin of rust/ports/src/bound_rows.rs (the proof of two-way binding: no original of crymbleui
# binds): a form whose two inputs (one Source), checkbox and combo box are bound to Sources the app keeps, and a list
# whose rows (ids row_<key>) each bind an input to the row's own Source; a timer rotates the rows, inserts one and
# removes one, in turn, every second. What the build computes from a Source (the greeting) shows at the next rebuild
# (Inc).
module Twins
  class BoundRows < CrymbleUI::App
    @name = CrymbleUI::Source(String).new("")
    @done = CrymbleUI::Source(Bool).new(false)
    @pick = CrymbleUI::Source(Int32).new(1)
    @rows = ["a", "b", "c"]
    @values = {} of String => CrymbleUI::Source(String)
    @ticks = 0
    @count = 0

    def on_start
      every(1.second) { tick; request_rebuild }
    end

    # each second in turn: the first row moves to the end, a new row comes second, the first row leaves
    private def tick : Nil
      @ticks += 1
      case @ticks % 3
      when 1 then @rows = @rows[1..] + [@rows[0]]
      when 2 then @rows.insert(1, "n#{@ticks}")
      else        @rows.shift
      end
    end

    def build : CrymbleUI::Widget
      window("Bound rows", 420, 360) do
        vstack(id: "main", spacing: 6) do
          text("Hello, #{@name.get} (#{@count}, #{@done.get}, #{@pick.get})", id: "hello")
          text_input(bind: @name, id: "name", placeholder: "Name")
          text_input(bind: @name, id: "echo", placeholder: "Echo")
          hstack(spacing: 6) do
            checkbox("Done", bind: @done, id: "done")
            combo_box(["a", "b", "c"], bind: @pick, id: "pick")
            button("Inc", id: "inc") { @count += 1; request_rebuild }
          end
          vstack(id: "list", spacing: 2) do
            @rows.each do |k|
              src = @values[k] ||= CrymbleUI::Source(String).new("v#{k}")
              hstack(id: "row_#{k}", spacing: 4) do
                text(k)
                text_input(bind: src, id: "in_#{k}", width: 120)
              end
            end
          end
        end
      end
    end
  end
end
