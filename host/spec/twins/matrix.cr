# The matrix apps of rust/ports/src/prices.rs, sticky.rs, sticky_write.rs and merged.rs, as Crystal writes them: a VirtualMatrix
# over an adapter of crymbleui's, kept across builds; a structure change is announced (`invalidate_all!`), a data
# change is a rebuild (every rebuild makes the cells again)
module Twins
  # The prices: rows of numbers, a text cell each, an offset added to every one
  class PricesTable
    include CrymbleUI::Widgets::VirtualMatrix::HeaderlessMatrixAdapter

    COLS = 100

    property offset = 0.0
    @rows : Array(Array(Float64))

    def initialize(n : Int32)
      @rows = Array.new(n) { |r| PricesTable.row(r) }
    end

    # Row `r`'s numbers (as the port computes them)
    def self.row(r : Int32) : Array(Float64)
      Array.new(COLS) { |c| ((r * 7919 + c * 104729) % 100_000) / 100.0 }
    end

    # `n` rows more
    def grow(n : Int32) : Nil
      (0...n).each { @rows << PricesTable.row(@rows.size) }
    end

    def row_count : Int32
      @rows.size
    end

    def col_count : Int32
      COLS
    end

    def cell_paint(row : Int32, col : Int32) : CrymbleUI::Widget
      CrymbleUI::Text.new("%.2f" % (@rows[row][col] + @offset), padding: 4.0)
    end
  end

  # A table of 10,000 x 100 numbers: a button changes every cell's data, another the row count
  class Prices < CrymbleUI::App
    @table = PricesTable.new(10_000)

    def build : CrymbleUI::Widget
      window("Prices", 1290, 900) do
        vstack(spacing: 4.0, padding: 4.0) do
          hstack(spacing: 6.0) do
            button("Bump", id: "bump") { @table.offset += 1.0; request_rebuild }
            button("Grow", id: "grow") { @table.grow(1000); @table.invalidate_all!; request_rebuild }
            text("#{@table.row_count} rows", id: "rows")
          end
          expanded do
            widget(CrymbleUI::VirtualMatrix.new(adapter: @table, id: "prices"))
          end
        end
      end
    end
  end

  # Tutorial 22's sheet without its merged headers: two sticky header rows and columns, wider and taller, text headers,
  # a checkbox and a button cell, input cells that write back (into the sheet, without a rebuild: tutorial 22's way)
  class StickySheet
    include CrymbleUI::Widgets::VirtualMatrix::MatrixAdapter

    property on_button_click : Proc(Nil) = -> { }
    @edits = {} of {Int32, Int32} => String

    def initialize(@n : Int32)
    end

    def resize(@n : Int32) : Nil
      @edits.clear
    end

    def get_scrollorder : {Array(Int32), Array(Int32)}
      {(2...2 + @n).to_a + [1, 0], (2...2 + @n).to_a + [1, 0]}
    end

    def get_sizes : {Array(Float64), Array(Float64)}
      {Array.new(2 + @n) { |r| r < 2 ? 1.5 : 1.0 }, Array.new(2 + @n) { |c| c < 2 ? 3.0 : 5.0 }}
    end

    def cell_paint(row : Int32, col : Int32) : CrymbleUI::Widget
      white = CrymbleUI::Color.new(255, 255, 255, 255)
      v = @edits[{row, col}]? || StickySheet.label(row, col)
      return CrymbleUI::Text.new(v, background_color: white, padding: 4.0) if row < 2 && col < 2
      return CrymbleUI::Text.new(v, color: CrymbleUI::Color.new(60, 90, 180, 255), background_color: white, padding: 4.0) if col < 2
      return CrymbleUI::Text.new(v, color: CrymbleUI::Color.new(180, 100, 40, 255), background_color: white, padding: 4.0) if row < 2
      return CrymbleUI::Checkbox.new("Check", checked: false) { } if row == 10 && col == 5
      return CrymbleUI::Button.new("Click") { @on_button_click.call } if row == 11 && col == 5
      CrymbleUI::TextInput.new(value: v, mode: CrymbleUI::TextInputMode::QuickEntry) { |s| @edits[{row, col}] = s }
    end

    # A cell's label before it is edited (tutorial 22's)
    def self.label(row : Int32, col : Int32) : String
      return "" if row < 2 && col < 2
      return "r#{col + 1}#{letter((row - 2) // (col == 0 ? 4 : 2))}" if col < 2
      return "c#{row + 1}#{letter((col - 2) // (row == 0 ? 4 : 2))}" if row < 2
      "(#{row - 2},#{col - 2})"
    end

    def self.letter(i : Int32) : String
      r = "a"
      i.times { r = r.succ }
      r
    end
  end

  class Sticky < CrymbleUI::App
    property grid_size = 20
    property checked = false
    @sheet = StickySheet.new(20)

    def build : CrymbleUI::Widget
      @sheet.on_button_click = -> { self.checked = !checked; request_rebuild }
      window("Sticky", 720, 440) do
        vstack(padding: 10.0, spacing: 5.0) do
          text("Grid: #{grid_size}×#{grid_size} data cells, 2 sticky row + 2 sticky col headers")
          hstack(spacing: 10.0) do
            [20, 200].each do |n|
              button("#{n}²") { self.grid_size = n; @sheet.resize(n); @sheet.invalidate_all!; request_rebuild }
            end
            checkbox("Toggled by grid button", checked: checked) { }
          end
          expanded do
            widget(CrymbleUI::VirtualMatrix.new(adapter: @sheet, id: "matrix",
              content_background_color: CrymbleUI::Color.new(200, 200, 205, 255), cursor_highlight_delta: -40))
          end
        end
      end
    end
  end

  # Input cells whose write-back rebuilds (`request_rebuild`, what a `state` setter does): the twin of the port
  # sticky_write. It PINS crymbleui's behaviour - the rebuild makes the editing cell again and the edit restarts at
  # each key - and is a crymbleui finding, not an example to copy
  class WriteSheet
    include CrymbleUI::Widgets::VirtualMatrix::HeaderlessMatrixAdapter
    property on_write : Proc(Nil) = -> { }
    getter edits = {} of {Int32, Int32} => String

    def row_count : Int32
      20
    end

    def col_count : Int32
      6
    end

    def cell_paint(row : Int32, col : Int32) : CrymbleUI::Widget
      v = @edits[{row, col}]? || "(#{row},#{col})"
      CrymbleUI::TextInput.new(value: v, mode: CrymbleUI::TextInputMode::QuickEntry) { |s| @edits[{row, col}] = s; @on_write.call }
    end
  end

  class EditWrite < CrymbleUI::App
    @sheet = WriteSheet.new

    def build : CrymbleUI::Widget
      @sheet.on_write = -> { request_rebuild }
      window("W", 720, 440) do
        vstack do
          text("edits: " + @sheet.edits.to_a.sort.map { |k, v| "#{k[0]},#{k[1]}=#{v}" }.join(" "), id: "edits")
          expanded do
            widget(CrymbleUI::VirtualMatrix.new(adapter: @sheet, id: "m"))
          end
        end
      end
    end
  end

  # Tutorial 22's merged headers over text cells: the header row 0 spans 4 columns, row 1 two, column 0 four rows,
  # column 1 two; the corner's rows each one span; a data block of 3 x 3; a merge (6, 2)-(8, 3) whose top-left is an
  # input, its edit kept in the sheet (a click at the matrix's centre lands inside the merge, off that cell); a merge
  # across the pinned rows (1, 6)-(3, 7) (header row 1 and two data rows).
  # Regroup moves the block a cell down and right and ends the pinned one; Empty leaves no line at all, and no span:
  # each a change of the structure, announced (`invalidate_all!`) as crymbleui's adapter contract asks. Change makes
  # the block glow, fading over 3 s of the held clock, and announces a cell of it each 16 ms while it glows: nothing
  # else brings a frame in a window (crymbleui's own signal, the matrix's `mark_cursor_overlay_dirty`, is a widget
  # method a Rust handle does not offer: the twin brings its frames as the port can)
  class MergedSheet
    include CrymbleUI::Widgets::VirtualMatrix::MatrixAdapter

    property regrouped = false
    property empty = false
    # when Change was pressed, in milliseconds of the session's held clock
    property since : Int64? = nil
    @edits = {} of {Int32, Int32} => String

    def initialize(@n : Int32)
    end

    def get_scrollorder : {Array(Int32), Array(Int32)}
      return { [] of Int32, [] of Int32 } if @empty
      {(2...2 + @n).to_a + [1, 0], (2...2 + @n).to_a + [1, 0]}
    end

    def get_sizes : {Array(Float64), Array(Float64)}
      return { [] of Float64, [] of Float64 } if @empty
      {Array.new(2 + @n) { |r| r < 2 ? 1.5 : 1.0 }, Array.new(2 + @n) { |c| c < 2 ? 3.0 : 5.0 }}
    end

    def cell_get_bounding_box(row : Int32, col : Int32) : Tuple(Tuple(Int32, Int32), Tuple(Int32, Int32))
      return { {row, col}, {row, col} } if @empty
      b = @regrouped ? 5 : 4
      return { {b, b}, {b + 2, b + 2} } if b <= row <= b + 2 && b <= col <= b + 2
      return { {6, 2}, {8, 3} } if 6 <= row <= 8 && 2 <= col <= 3
      return { {1, 6}, {3, 7} } if !@regrouped && 1 <= row <= 3 && 6 <= col <= 7
      return { {row, 0}, {row, 1} } if row < 2 && col < 2
      if col < 2
        span = col == 0 ? 4 : 2
        start = 2 + ((row - 2) // span) * span
        return { {start, col}, {Math.min(start + span, 2 + @n) - 1, col} }
      end
      if row < 2
        span = row == 0 ? 4 : 2
        start = 2 + ((col - 2) // span) * span
        return { {row, start}, {row, Math.min(start + span, 2 + @n) - 1} }
      end
      { {row, col}, {row, col} }
    end

    def self.now_ms : Int64
      (CrymbleUIHost::Session.local_now || Time.local).to_unix_ms
    end

    # the glow Change starts on the block, fading over 3 s
    def left : Int64
      (s = @since) ? {3000_i64 - (MergedSheet.now_ms - s), 0_i64}.max : 0_i64
    end

    def has_active_highlights? : Bool
      left > 0
    end

    def cell_highlight_alpha(row : Int32, col : Int32) : UInt8
      b = @regrouped ? 5 : 4
      b <= row < b + 3 && b <= col < b + 3 ? (255 * left // 3000).to_u8 : 0_u8
    end

    def cell_paint(row : Int32, col : Int32) : CrymbleUI::Widget
      white = CrymbleUI::Color.new(255, 255, 255, 255)
      v = StickySheet.label(row, col)
      return CrymbleUI::Text.new(v, color: CrymbleUI::Color.new(60, 90, 180, 255), background_color: white, padding: 4.0) if col < 2 && row >= 2
      return CrymbleUI::Text.new(v, color: CrymbleUI::Color.new(180, 100, 40, 255), background_color: white, padding: 4.0) if row < 2 && col >= 2
      if row == 6 && col == 2
        v = @edits[{row, col}]? || v
        return CrymbleUI::TextInput.new(value: v, mode: CrymbleUI::TextInputMode::QuickEntry) { |s| @edits[{row, col}] = s }
      end
      CrymbleUI::Text.new(v, background_color: white, padding: 4.0)
    end
  end

  class Merged < CrymbleUI::App
    @sheet = MergedSheet.new(20)
    # the timer that signals the glow, while it glows
    @glow : CrymbleUI::Timer? = nil

    def build : CrymbleUI::Widget
      window("Merged", 720, 440) do
        vstack(padding: 10.0, spacing: 5.0) do
          hstack(spacing: 10.0) do
            text(@sheet.regrouped ? "Regrouped" : "Grouped", id: "grouping")
            button("Regroup") { @sheet.regrouped = !@sheet.regrouped; @sheet.invalidate_all!; request_rebuild }
            button("Empty") { @sheet.empty = !@sheet.empty; @sheet.invalidate_all!; request_rebuild }
            button("Change") { @sheet.since = MergedSheet.now_ms; glow; request_rebuild }
          end
          expanded do
            widget(CrymbleUI::VirtualMatrix.new(adapter: @sheet, id: "matrix",
              content_background_color: CrymbleUI::Color.new(200, 200, 205, 255), cursor_highlight_delta: -40))
          end
        end
      end
    end

    private def glow : Nil
      @glow ||= every(16.milliseconds) do
        if @sheet.has_active_highlights?
          b = @sheet.regrouped ? 5 : 4
          @sheet.invalidate_cell!(b, b)
        else
          @glow.try(&.cancel)
          @glow = nil
        end
      end
    end
  end
end
