require "./spec_helper"

# A MATRIX over a foreign side's grid (matrix.cr), the foreign side written in Crystal: what crosses (a cell each cell
# crymbleui makes, a structure each build, each question crymbleui asks while the foreign side answers it), the structure
# followed (announced only when it changed), the cell refused when it is not one element, a cell's actions named by
# the id its answer carried and the cells that left told (never one still shown), a cell's action after it left
# refused.

class GridState
  property rows = 1000
  property sizes : Array(Float64)? = nil
  property order : Array(Int32)? = nil
  property two = false
  property label = "plain"
  property cols = 10
  # the cells are two buttons in an hstack (actions 0 and 1)
  property button = false
  # the matrices the build places, by id (nil: none)
  property matrices = ["m"] of String?
  # bytes after the structure answer
  property tail = 0
  # the id a cell's answer carries instead of its own (nil: its own)
  property id : UInt32? = nil
  # the cells are matrices
  property nested = false
  # each text cell has the id "c<row>.<col>"
  property ids = false
  # what each cell writes instead of its text: "statement" (an hstack around a statement), "function" (a multi-select
  # combo_box with a summary), "root statement" (the statement alone), "unplaced" (an unplaced element: its text)
  property inner : String? = nil
  # how many custom widget kinds the foreign side's registry holds (a cell "custom" is of the last)
  property held = 0_u32
  # the span (merged cell) the foreign side answers for a cell of a matrix's lens: r0, c0, r1, c1, or nil for one its
  # default answers (-1 0 0 0 on the wire); no proc: it answers none (u8 0)
  property span : Proc(UInt32, Int32, Int32, {Int32, Int32, Int32, Int32}?)? = nil
  # what the span answer writes instead of a good one: "tag" (a tag 2), "short" (a cell short), "tail" (a byte after
  # it), "default" (a default's -1 followed by 1 0 0)
  property span_fault : String? = nil
  # how the foreign side answers an adapter def ("The adapter"): given the lens, the def's name and its arguments,
  # it writes the value and says true, or says false (its default: u8 0); no proc: it answers none
  property answer : Proc(UInt32, String, CrymbleUIHost::Reader, CrymbleUIHost::Writer, Bool)? = nil
  # what the adapter answer writes instead of a good one: "tail" (a byte after the value), "tag" (a tag 2), "after
  # none" (a byte after the tag 0)
  property answer_fault : String? = nil
  # the cells are QuickEntry text inputs (action 0), their value "row.col"
  property inputs = false
  # an adapter question whose first argument is this row is handed on to another grid's default (u8 2)
  property hand_row : Int32? = nil
  # the foreign side answers its events "ran none of the app's code" (2, nil here: a worker's mailbox tick that found
  # nothing queued)
  property ran_nothing = false
end

# The foreign side: the build places one matrix (lens 0), its cells are "row.col" texts
class GridSide < CrymbleUIHost::Foreign
  getter state : GridState
  getter builds = 0
  getter cells_asked = 0
  getter structures_asked = 0
  getter events = [] of Bytes
  # the ids of the cells with actions shown and not told to have left (kept as the Rust side keeps their actions:
  # from 1 again after a build), the events that told cells left, and what such an event got wrong (an event raised
  # inside a frame would be lost: crymbleui recovers from a frame that raises)
  getter kept = {} of UInt32 => {Int32, Int32}
  getter lefts = 0
  getter wrong = [] of String
  @next_id = 0_u32
  @out = CrymbleUIHost::Writer.new
  @ui = Enc::Ui.new

  def initialize(@state : GridState, &@build : Enc::Ui, GridState -> Nil)
  end

  def build_bytes : Bytes
    @builds += 1
    @kept.clear
    @next_id = 0_u32
    @ui = Enc::Ui.new
    @build.call(@ui, @state)
    @ui.bytes
  end

  def event(slot : UInt32, payload : Bytes) : Bool?
    if slot == CrymbleUIHost::GenApp::CELLS_LEFT
      @lefts += 1
      r = CrymbleUIHost::Reader.new(payload)
      r.u32.times { id = r.u32; @kept.delete(id) || (@wrong << "cell id #{id} left, but it is not kept") }
      @wrong << "the cells-left payload does not end after its ids" unless r.done?
      return false
    end
    @events << payload.dup
    @log << "event"
    @state.ran_nothing ? nil : false
  end

  def grid(lens : UInt32, row : Int32, col : Int32) : Bytes
    row < 0 ? structure : cell(row, col)
  end

  def kinds : UInt32
    @state.held
  end

  # every adapter question and every event, in order: "<def> <lens>" and "event"
  getter log = [] of String

  # the log without the questions crymbleui asks every frame (PER_FRAME)
  def asked : Array(String)
    @log.reject { |l| PER_FRAME.any? { |d| l.starts_with?(d + " ") } }
  end

  def adapter(lens : UInt32, k : UInt32, args : Bytes) : Bytes
    name = CrymbleUIHost::GridAdapter::ANSWER_DEFS[k]
    @log << "#{name} #{lens}"
    @out.clear
    f = state.answer
    if (h = state.hand_row) && args.size >= 4 && IO::ByteFormat::LittleEndian.decode(Int32, args[0, 4]) == h
      @out.u8(2)
    elsif f
      @out.u8(state.answer_fault == "tag" ? 3_u8 : 1_u8)
      r = CrymbleUIHost::Reader.new(args)
      unless f.call(lens, name, r, @out)
        @out.clear
        @out.u8(0)
      end
    else
      @out.u8(0)
    end
    @out.u8(0) if state.answer_fault == "tail" || state.answer_fault == "after none"
    @out.to_slice
  end

  # every span question: lens, def, first row, first column, rows, columns
  getter spans_asked = [] of {UInt32, UInt32, Int32, Int32, Int32, Int32}

  def spans(lens : UInt32, k : UInt32, row : Int32, col : Int32, rows : Int32, cols : Int32) : Bytes
    @spans_asked << {lens, k, row, col, rows, cols}
    @out.clear
    f = state.span
    unless f
      @out.u8(0)
      return @out.to_slice
    end
    @out.u8(state.span_fault == "tag" ? 2_u8 : 1_u8)
    rows.times do |i|
      cols.times do |j|
        next if state.span_fault == "short" && i == rows - 1 && j == cols - 1
        if b = f.call(lens, row + i, col + j)
          b.each { |v| @out.i32(v) }
        else
          @out.i32(-1)
          3.times { @out.i32(state.span_fault == "default" ? 1 : 0) }
        end
      end
    end
    @out.u8(0) if state.span_fault == "tail"
    @out.to_slice
  end

  private def structure : Bytes
    @structures_asked += 1
    @out.clear
    @out.i32(state.rows)
    @out.i32(state.cols)
    if o = state.order
      @out.u8(1)
      [o, (0...state.cols).to_a].each { |a| @out.u32(a.size.to_u32); a.each { |x| @out.i32(x) } }
    else
      @out.u8(0)
    end
    if s = state.sizes
      @out.u8(1)
      [s, Array.new(state.cols, 5.0)].each { |a| @out.u32(a.size.to_u32); a.each { |x| @out.f64(x) } }
    else
      @out.u8(0)
    end
    state.tail.times { @out.u8(0) }
    @out.to_slice
  end

  private def cell(row : Int32, col : Int32) : Bytes
    @cells_asked += 1
    ui = Enc::Ui.new
    id = state.button || state.inputs ? (@next_id += 1) : 0_u32
    @kept[id] = {row, col} unless id == 0
    ui.w.u32(state.id || id)
    if state.button
      ui.el("hstack") do
        2.times { |k| ui.el("button", {"label" => "#{row}.#{col}.#{k}"} of String => Enc::V, action: k) }
      end
      return ui.bytes.dup
    end
    if state.nested
      ui.el("virtual_matrix", {"adapter" => 0} of String => Enc::V)
      return ui.bytes.dup
    end
    if state.inputs
      quick = Enc.dump.enums["TextInputMode"].find! { |m| m[0] == "QuickEntry" }[1]
      ui.el("text_input", {"value" => "#{row}.#{col}", "mode" => quick} of String => Enc::V, action: 0)
      return ui.bytes.dup
    end
    case state.inner
    when "statement"
      ui.el("hstack") do
        ui.el("on_closed", action: 0xC000_0000_u32.to_i32!)
        ui.el("text", {"content" => "x"} of String => Enc::V)
      end
      return ui.bytes.dup
    when "function"
      ui.el("combo_box", {"items" => ["a", "b"] of Enc::V, "selected" => [0] of Enc::V, "summary" => 0} of String => Enc::V, action: 0)
      return ui.bytes.dup
    when "root statement"
      ui.el("on_closed", action: 0xC000_0000_u32.to_i32!)
      return ui.bytes.dup
    when "custom"
      ui.el("custom", {"widget" => [(state.held - 1).to_i32, Bytes[1], "Pip"] of Enc::V, "id" => "pip"} of String => Enc::V)
      return ui.bytes.dup
    when "unplaced"
      ui.el("unplaced", value: -> { ui.el("text", {"content" => "cellunplaced"} of String => Enc::V); nil })
      return ui.bytes.dup
    when "hover"
      ui.el("hstack") { ui.el("on_hover_change", action: 0xC000_0000_u32.to_i32!) }
      return ui.bytes.dup
    when "user data"
      ui.el("button", {"label" => "u", "user_data" => "x"} of String => Enc::V, action: 0)
      return ui.bytes.dup
    when "binding" # a foreign side that does not refuse it first: the place of a binding the cell has no build for
      ui.el("text_input", {"bind" => 0} of String => Enc::V)
      return ui.bytes.dup
    end
    args = {"content" => "#{row}.#{col}"} of String => Enc::V
    args["id"] = "c#{row}.#{col}" if state.ids
    ui.el("text", args)
    ui.el("text", {"content" => "more"} of String => Enc::V) if state.two
    ui.bytes.dup
  end
end

# The spies: every announcement and every cell_read the matrix makes of a GridAdapter
class CrymbleUIHost::GridAdapter
  class_property announced = 0
  class_property reads = 0

  def invalidate_all!
    @@announced += 1
    super
  end

  def cell_read(row : Int32, col : Int32) : String
    @@reads += 1
    previous_def
  end

  # the spans crymbleui asks (its calls, against the tiles that cross)
  class_property boxes = 0

  def cell_get_bounding_box(row : Int32, col : Int32) : Tuple(Tuple(Int32, Int32), Tuple(Int32, Int32))
    @@boxes += 1
    previous_def
  end
end

# The spy of every refusal outside a build (an answer's, a span's): a host app is poisoned by it (HostApp)
class CrymbleUIHost::GenApp
  class_property refusals = 0

  protected def refused(ex : Exception) : Nil
    @@refusals += 1
    previous_def
  end
end

# Tutorial 22's spans over a matrix of `GridState` (two header rows and columns; a header row's cells span 4 or 2
# columns, a header column's 4 or 2 rows, a corner row both header columns) plus a 3 x 3 block at rows 20..22,
# columns 4..6; lens 1 (a second matrix) answers none of them but the block, moved to rows 30..32
def tutorial_spans(rows = 1000, cols = 10) : Proc(UInt32, Int32, Int32, {Int32, Int32, Int32, Int32}?)
  ->(lens : UInt32, r : Int32, c : Int32) do
    if lens == 1
      30 <= r <= 32 && 4 <= c <= 6 ? {30, 4, 32, 6} : nil
    elsif 20 <= r <= 22 && 4 <= c <= 6
      {20, 4, 22, 6}
    elsif r < 2 && c < 2
      {r, 0, r, 1}
    elsif c < 2
      span = c == 0 ? 4 : 2
      start = 2 + ((r - 2) // span) * span
      {start, c, {start + span - 1, rows - 1}.min, c}
    elsif r < 2
      span = r == 0 ? 4 : 2
      start = 2 + ((c - 2) // span) * span
      {r, start, r, {start + span - 1, cols - 1}.min}
    end.as({Int32, Int32, Int32, Int32}?)
  end
end

private def matrix_app(state = GridState.new) : {GridSide, CrymbleUIHost::Session}
  side = GridSide.new(state) do |ui, s|
    ui.el("window", {"title" => "M", "width" => 600, "height" => 400} of String => Enc::V) do
      ui.el("vstack") do
        ui.el("text", {"content" => s.label, "id" => "label"} of String => Enc::V)
        s.matrices.each_with_index do |id, i|
          args = {"adapter" => i} of String => Enc::V
          args["id"] = id if id
          ui.el("expanded") { ui.el("virtual_matrix", args) }
        end
      end
    end
  end
  {side, CrymbleUIHost::Session.new(CrymbleUIHost::GenApp.new(side))}
end

private def wheel(s, notches : Float64)
  s.act(3, "m", CrymbleUIHost::Session.f64_bytes(notches))
end

private def rebuild(s)
  s.act(6, "", Bytes.empty)
end

private def matrix(s) : CrymbleUI::VirtualMatrix
  s.driver.find("m").as(CrymbleUI::VirtualMatrix)
end

describe "a matrix over the foreign side's grid" do
  it "keeps the handle table bounded while a find names cells the matrix makes anew, without a rebuild (10,000 ticks)" do
    state = GridState.new
    state.ids = true
    side, s = matrix_app(state)
    s.driver.settle
    app = s.app.as(CrymbleUIHost::GenApp)
    calls = CrymbleUIHost::Calls.new(app)
    builds = side.builds
    text = Enc.dump.class_of("Text").to_u32
    asked = side.cells_asked
    most = 0
    prop = Enc.dump.prop("Text", "text").to_u32
    last = Bytes.empty
    10_000.times do |tick|
      wheel(s, tick.even? ? -500.0 : 500.0) # row 0 out of view, then back: the matrix asks for the cell again
      unless last.empty? # the cell found last left the live tree: its handle writes nothing
        w = CrymbleUIHost::Writer.new
        w.io.write(last)
        w.u32(prop)
        w.str("into the cell that left")
        calls.call(CrymbleUIHost::HandleCalls::SET, w.to_slice.dup).should eq Bytes[0]
        last = Bytes.empty
      end
      w = CrymbleUIHost::Writer.new
      w.str("c0.0")
      w.u32(text)
      answer = calls.call(CrymbleUIHost::HandleCalls::FIND, w.to_slice.dup)
      if tick.odd?
        answer[0].should eq 1
        last = answer[1, 8].dup # its generation and index
      end
      most = {most, app.live_handles}.max
    end
    side.builds.should eq builds
    (side.cells_asked - asked).should be > 5_000 # the cell made anew, and found again and again
    most.should be <= 64
    s.close
  end

  it "keeps the handle table bounded while a find_all from the root names cells the matrix makes anew (1,000 ticks)" do
    side, s = matrix_app
    s.driver.settle
    app = s.app.as(CrymbleUIHost::GenApp)
    calls = CrymbleUIHost::Calls.new(app)
    builds = side.builds
    text = Enc.dump.class_of("Text").to_u32
    r = CrymbleUIHost::Reader.new(calls.call(CrymbleUIHost::HandleCalls::ROOT, Bytes.empty))
    r.u8.should eq 1
    head = {r.u32, r.u32}
    asked = side.cells_asked
    most = 0
    found = 0
    1_000.times do |tick| # a screen of cells made anew and found each tick, a sweep each tick or two: 1,000 suffice
      wheel(s, tick.even? ? -500.0 : 500.0) # the visible cells out of view, then back: made anew
      w = CrymbleUIHost::Writer.new
      w.u32(head[0])
      w.u32(head[1])
      w.u32(text)
      a = CrymbleUIHost::Reader.new(calls.call(CrymbleUIHost::HandleCalls::FIND_ALL, w.to_slice.dup))
      found = {found, a.u32.to_i32}.max
      most = {most, app.live_handles}.max
    end
    side.builds.should eq builds
    (side.cells_asked - asked).should be > 20_000 # cells made anew, all found
    found.should be > 20
    most.should be <= 2 * found + 66 # the live cells found, the root, what one doubling holds
    s.close
  end

  it "keeps a handle held across the table's sweeps: it still writes its widget, and a find answers its place again" do
    state = GridState.new
    state.ids = true
    side, s = matrix_app(state)
    s.driver.settle
    app = s.app.as(CrymbleUIHost::GenApp)
    calls = CrymbleUIHost::Calls.new(app)
    find = ->(id : String) do
      w = CrymbleUIHost::Writer.new
      w.str(id)
      w.u32(Enc.dump.class_of("Text").to_u32)
      r = CrymbleUIHost::Reader.new(calls.call(CrymbleUIHost::HandleCalls::FIND, w.to_slice.dup))
      r.u8 == 1 ? {r.u32, r.u32} : nil
    end
    find.call("c0.0").should_not be_nil # place 0: a cell, which leaves
    label = find.call("label").not_nil!  # place 1: a text that stays
    builds = side.builds
    most = 0
    200.times do |tick|
      wheel(s, tick.even? ? -500.0 : 500.0) # the cell out of view and back: made anew, found anew
      find.call("c0.0").should_not be_nil if tick.odd?
      most = {most, app.live_handles}.max
    end
    most.should be >= 32 # the table swept
    app.live_handles.should be < most
    w = CrymbleUIHost::Writer.new
    w.u32(label[0])
    w.u32(label[1])
    w.u32(Enc.dump.prop("Text", "text").to_u32)
    w.str("held across the sweeps")
    calls.call(CrymbleUIHost::HandleCalls::SET, w.to_slice.dup).should eq Bytes[1]
    app.find("label").as(CrymbleUI::Text).text.should eq "held across the sweeps"
    find.call("label").should eq label
    side.builds.should eq builds
    s.close
  end

  it "shows the foreign side's cells, one crossing each cell made, and a structure each build" do
    side, s = matrix_app
    s.driver.settle
    log = s.text_log.map(&.[0])
    log.should contain("0.0")
    log.should contain("3.2")
    side.cells_asked.should eq(matrix(s).@active_cells.size)
    side.structures_asked.should eq(side.builds)
    s.close
  end

  it "crosses nothing on a frame that makes no cell, and cell_read once: a foreign side leaving it to its default" do
    side, s = matrix_app
    s.driver.settle
    cells = side.cells_asked
    20.times { s.driver.advance(0.1) }
    side.cells_asked.should eq(cells)
    reads = CrymbleUIHost::GridAdapter.reads
    wheel(s, -1.0)
    made = side.cells_asked - cells
    made.should be > 0
    (CrymbleUIHost::GridAdapter.reads - reads).should be > made # the matrix polls every visible cell
    side.log.count("cell_read 0").should eq 1                    # the first crossed: its default, crymbleui's since
    side.structures_asked.should eq(side.builds)
    s.close
  end

  it "announces a structure change, and nothing on an equal one; a carried width stays" do
    side, s = matrix_app
    s.driver.settle
    matrix(s).@col_widths[0] = 9.0
    before = CrymbleUIHost::GridAdapter.announced
    side.state.label = "relabelled"
    rebuild(s)
    CrymbleUIHost::GridAdapter.announced.should eq(before)
    matrix(s).@col_widths[0].should eq(9.0)
    side.state.rows = 2000
    rebuild(s)
    CrymbleUIHost::GridAdapter.announced.should eq(before + 1)
    matrix(s).rows.should eq(2000)
    side.state.sizes = Array.new(2000, 2.0)
    rebuild(s)
    CrymbleUIHost::GridAdapter.announced.should eq(before + 2)
    matrix(s).@row_heights[0].should eq(2.0)
    side.state.order = (1...2000).to_a + [0]
    rebuild(s)
    CrymbleUIHost::GridAdapter.announced.should eq(before + 3)
    rebuild(s)
    CrymbleUIHost::GridAdapter.announced.should eq(before + 3)
    s.close
  end

  it "refuses a cell that is not one element, and a structure that does not hold" do
    side, s = matrix_app
    s.driver.settle
    side.state.two = true
    # asked as the matrix asks it (crymbleui recovers from a frame that raises: the host app's failure path poisons it)
    expect_raises(CrymbleUIHost::Refusal, /cell \(3, 4\) wrote more than one element/) do
      matrix(s).adapter.not_nil!.cell_paint(3, 4)
    end
    s.close
    side, s = matrix_app
    side.state.order = [0, 0] + (2...1000).to_a
    expect_raises(CrymbleUIHost::Refusal, /the row scroll order .* is not each of the 1000 rows once/) { s.app.build }
    s.close
    side, s = matrix_app
    side.state.sizes = [1.0]
    expect_raises(CrymbleUIHost::Refusal, /the row sizes .* are not 1000 finite sizes/) { s.app.build }
    s.close
    [Array.new(999, 1.0) + [Float64::NAN], Array.new(999, 1.0) + [-1.0]].each do |sizes|
      side, s = matrix_app
      side.state.sizes = sizes
      expect_raises(CrymbleUIHost::Refusal, /the row sizes .* are not 1000 finite sizes of at least 0/) { s.app.build }
      s.close
    end
    {-1, 0}.each do |rows|
      side, s = matrix_app
      side.state.rows, side.state.cols = rows, -1 - rows
      expect_raises(CrymbleUIHost::Refusal, /a matrix of #{rows} x #{-1 - rows}: counts are not negative/) { s.app.build }
      s.close
    end
    side, s = matrix_app
    side.state.tail = 3
    expect_raises(CrymbleUIHost::Refusal, /the structure answer ends after its sizes: 3 bytes follow/) { s.app.build }
    s.close
  end

  it "refuses a count the answer cannot hold before it allocates anything from it" do
    side, s = matrix_app
    side.state.rows, side.state.order = Int32::MAX, [0]
    before = GC.stats.total_bytes
    expect_raises(CrymbleUIHost::Refusal, /the row scroll order .* is not each of the 2147483647 rows once/) { s.app.build }
    (GC.stats.total_bytes - before).should be < 10_000_000
    s.close
  end

  it "fires a cell's action with the id its answer carried and its slot; an older build's is refused" do
    side, s = matrix_app
    side.state.button = true
    s.driver.settle
    cell = matrix(s).adapter.not_nil!.cell_paint(3, 4).children[1].as(CrymbleUI::Button)
    id = side.kept.select { |_, v| v == {3, 4} }.keys.max # the last one made at (3, 4)
    cell.on_click_callback.not_nil!.call
    head = CrymbleUIHost::Writer.new
    head.u32(id)
    head.u32(1_u32) # the second of two
    side.events.should eq([head.to_slice])
    rebuild(s)
    expect_raises(CrymbleUIHost::Refusal, /an action of build \d+ fired while build \d+ is live/) do
      cell.on_click_callback.not_nil!.call
    end
    side.events.size.should eq(1)
    s.close
  end

  it "keeps a matrix's adapter by its id and its place among those of that id, and drops it when a build leaves it out" do
    side, s = matrix_app
    side.state.matrices = ["m", nil, nil]
    rebuild(s)
    grids = s.app.as(CrymbleUIHost::GenApp).@grids
    first = grids.dup
    first.keys.should eq([{"m", 1}, {nil, 1}, {nil, 2}])
    side.state.matrices = [nil, "m"]
    rebuild(s)
    grids.keys.sort_by(&.to_s).should eq([{"m", 1}, {nil, 1}].sort_by(&.to_s))
    grids[{"m", 1}].should be(first[{"m", 1}])
    grids[{nil, 1}].should be(first[{nil, 1}])
    side.state.matrices = [nil, nil, "m"]
    rebuild(s)
    grids[{nil, 2}].should_not be(first[{nil, 2}])
    grids[{nil, 1}].should be(first[{nil, 1}])
    s.close
  end

  it "refuses a matrix inside a matrix's cell" do
    side, s = matrix_app
    s.driver.settle
    side.state.nested = true
    expect_raises(CrymbleUIHost::Refusal, /a matrix inside a matrix's cell is not offered/) do
      matrix(s).adapter.not_nil!.cell_paint(3, 4)
    end
    s.close
  end

  it "refuses a statement and a function argument inside a matrix's cell (the host's own check)" do
    side, s = matrix_app
    s.driver.settle
    side.state.inner = "statement"
    expect_raises(CrymbleUIHost::Refusal, /a statement \(on_closed\) in a matrix's cell: a cell is made when crymbleui asks, outside its build/) do
      matrix(s).adapter.not_nil!.cell_paint(3, 4)
    end
    side.state.inner = "function"
    expect_raises(CrymbleUIHost::Refusal, /a function argument in a matrix's cell: a cell keeps actions only/) do
      matrix(s).adapter.not_nil!.cell_paint(3, 4)
    end
    s.close
  end

  it "refuses a binding in a matrix's cell (the host's own check: the wire's guard against any foreign side)" do
    side, s = matrix_app
    s.driver.settle
    side.state.inner = "binding"
    expect_raises(CrymbleUIHost::Refusal, /a binding in a matrix's cell: a cell is made when crymbleui asks, outside its build/) do
      matrix(s).adapter.not_nil!.cell_paint(3, 4)
    end
    s.close
  end

  it "takes a custom widget as a cell, its kind first used there: the cell's stream asks the foreign side's registry" do
    side, s = matrix_app
    s.driver.settle
    kind = CrymbleUIHost::Wire.kinds_known # a kind no stream named
    side.state.inner = "custom"
    side.state.held = kind + 1
    w = matrix(s).adapter.not_nil!.cell_paint(3, 4)
    {w.class, w.id}.should eq({CrymbleUIHost::ForeignWidget, "pip"})
    CrymbleUIHost::Wire.kinds_known.should eq kind + 1
    s.close
  end

  it "refuses an unplaced element in a matrix's cell, and makes no build table outside a build" do
    side, s = matrix_app
    s.driver.settle
    side.state.inner = "unplaced"
    expect_raises(CrymbleUIHost::Refusal, /an unplaced element \(unplaced\) in a matrix's cell: its widget lives as long as a build, and a cell is made when crymbleui asks, outside its build/) do
      matrix(s).adapter.not_nil!.cell_paint(3, 4)
    end
    s.app.as(CrymbleUIHost::GenApp).@building.should be_nil # no table of a build that is not being written
    s.close
  end

  it "refuses on_hover_change and an element with user data inside a matrix's cell; the hover act on a cell" do
    state = GridState.new
    state.ids = true
    side, s = matrix_app(state)
    s.driver.settle
    expect_raises(CrymbleUIHost::Refusal, /hover c0.0: goes through a VirtualMatrix, which acts on the cell under the mouse/) do
      s.act(15, "c0.0", Bytes.empty)
    end
    side.state.inner = "hover"
    expect_raises(CrymbleUIHost::Refusal, /a statement \(on_hover_change\) in a matrix's cell: a cell is made when crymbleui asks, outside its build/) do
      matrix(s).adapter.not_nil!.cell_paint(3, 4)
    end
    side.state.inner = "user data" # its handle slot: as `.handle()` in a cell
    expect_raises(CrymbleUIHost::Refusal, /a handle in a matrix's cell: a cell is made when crymbleui asks, outside its build/) do
      matrix(s).adapter.not_nil!.cell_paint(3, 4)
    end
    s.close
  end

  it "refuses a statement as a matrix's cell: a cell is one widget" do
    side, s = matrix_app
    s.driver.settle
    side.state.inner = "root statement"
    expect_raises(CrymbleUIHost::Refusal, /a statement \(on_closed\) as a matrix's cell: a cell is one widget/) do
      matrix(s).adapter.not_nil!.cell_paint(3, 4)
    end
    s.close
  end

  it "refuses a cell whose answer's id and actions disagree" do
    side, s = matrix_app
    s.driver.settle
    side.state.id = 9_u32
    expect_raises(CrymbleUIHost::Refusal, /cell \(3, 4\) wrote 0 actions under id 9: a cell with actions names them by an id above 0/) do
      matrix(s).adapter.not_nil!.cell_paint(3, 4)
    end
    side.state.button, side.state.id = true, 0_u32
    expect_raises(CrymbleUIHost::Refusal, /cell \(3, 4\) wrote 2 actions under id 0/) do
      matrix(s).adapter.not_nil!.cell_paint(3, 4)
    end
    s.close
  end

  it "tells the cells that left once those handed out doubled, never one still shown, so the ids kept stay bounded" do
    state = GridState.new
    state.button = true
    side, s = matrix_app(state)
    s.driver.settle
    adapter = matrix(s).adapter.not_nil!.as(CrymbleUIHost::GridAdapter)
    live_max = kept_max = shown_max = made_max = 0
    40.times do
      before = side.cells_asked
      wheel(s, -9.0)
      made_max = {made_max, side.cells_asked - before}.max
      live = matrix(s).@active_cells.values
      live_max = {live_max, live.size}.max
      kept_max = {kept_max, side.kept.size}.max
      shown = adapter.@shown
      shown_max = {shown_max, shown.size}.max
      # every cell crymbleui shows is kept, its id with the foreign side: no look freed a live cell
      held = shown.map(&.widget).to_set
      live.each { |w| held.should contain(w) }
      shown.each { |c| side.kept.has_key?(c.id).should be_true }
      side.kept.size.should eq(shown.size)
    end
    puts "\n[cells left] 40 steps of 9 notches: live <= #{live_max}, made a step <= #{made_max}, kept <= #{kept_max} (the host's list <= #{shown_max}), #{side.lefts} cells-left events"
    side.wrong.should be_empty
    side.lefts.should be > 0
    side.lefts.should be <= 40
    kept_max.should be <= 2 * live_max + made_max
    s.close
  end

  it "refuses a cell's action once the cell left, and forgets the last build's cells at a rebuild" do
    state = GridState.new
    state.button = true
    side, s = matrix_app(state)
    s.driver.settle
    adapter = matrix(s).adapter.not_nil!.as(CrymbleUIHost::GridAdapter)
    gone = adapter.@shown.first
    lefts = side.lefts
    10.times { |i| wheel(s, i.even? ? -1000.0 : 1000.0) unless gone.left? }
    gone.left?.should be_true
    side.lefts.should be > lefts
    side.kept.has_key?(gone.id).should be_false
    expect_raises(CrymbleUIHost::Refusal, /an action of cell \(#{gone.row}, #{gone.col}\) fired after the cell left its matrix/) do
      gone.widget.children[0].as(CrymbleUI::Button).on_click_callback.not_nil!.call
    end
    side.events.should be_empty
    rebuild(s)
    adapter.@shown.size.should eq(matrix(s).@active_cells.size)
    wheel(s, -9.0) # frames that look for cells that left: none of the last build's is among them
    wheel(s, -9.0)
    side.kept.keys.sort.should eq(adapter.@shown.map(&.id).sort)
    side.wrong.should be_empty
    s.close
  end

  it "answers a merged cell from the foreign side's spans: one crossing a tile, crymbleui's many calls from the memo", tags: "spans" do
    state = GridState.new
    state.span = tutorial_spans
    boxes = CrymbleUIHost::GridAdapter.boxes # from before the first frame
    side, s = matrix_app(state)
    s.driver.settle
    m = matrix(s)
    m.get_bounding_box({0, 5}).should eq({ {0, 2}, {0, 5} })
    m.get_bounding_box({1, 5}).should eq({ {1, 4}, {1, 5} })
    m.get_bounding_box({7, 0}).should eq({ {6, 0}, {9, 0} })
    m.get_bounding_box({1, 0}).should eq({ {1, 0}, {1, 1} })
    m.get_bounding_box({21, 5}).should eq({ {20, 4}, {22, 6} })
    m.get_bounding_box({5, 5}).should eq({ {5, 5}, {5, 5} }) # the foreign side's default: crymbleui's
    calls = CrymbleUIHost::GridAdapter.boxes - boxes
    calls.should be > 300
    # the first frame touches the tiles of rows 0..47, columns 0..9: a few, each asked once
    side.spans_asked.size.should be <= 4
    side.spans_asked.uniq.size.should eq side.spans_asked.size
    side.spans_asked.each { |q| {q[0], q[1], q[2] % 16, q[3] % 16}.should eq({0_u32, 0_u32, 0, 0}) }
    puts "\n[spans] the first frame: #{calls} span calls of crymbleui, #{side.spans_asked.size} tiles crossed"
    s.close
  end

  it "asks only the cells within the counts: an edge tile is clipped", tags: "spans" do
    state = GridState.new
    state.rows, state.cols = 10, 3
    state.span = ->(lens : UInt32, r : Int32, c : Int32) { r >= 10 || c >= 3 ? raise "cell (#{r}, #{c}) asked" : nil.as({Int32, Int32, Int32, Int32}?) }
    side, s = matrix_app(state)
    s.driver.settle
    matrix(s).get_bounding_box({9, 2}).should eq({ {9, 2}, {9, 2} })
    side.spans_asked.should eq [{0_u32, 0_u32, 0, 0, 10, 3}]
    s.close
  end

  it "crosses once for a matrix whose foreign side answers no span: crymbleui's default, asked again only after a build", tags: "spans" do
    side, s = matrix_app
    s.driver.settle
    wheel(s, -30.0)
    wheel(s, 30.0)
    matrix(s).get_bounding_box({40, 3}).should eq({ {40, 3}, {40, 3} })
    side.spans_asked.size.should eq 1
    rebuild(s)
    wheel(s, -30.0)
    side.spans_asked.size.should eq 2
    s.close
  end

  it "keeps the default's cells crymbleui's own beside the cells the foreign side answers in one tile", tags: "spans" do
    state = GridState.new
    state.span = ->(lens : UInt32, r : Int32, c : Int32) { r == 3 && c <= 1 ? {3, 0, 3, 1} : nil.as({Int32, Int32, Int32, Int32}?) }
    side, s = matrix_app(state)
    s.driver.settle
    matrix(s).get_bounding_box({3, 1}).should eq({ {3, 0}, {3, 1} })
    matrix(s).get_bounding_box({4, 1}).should eq({ {4, 1}, {4, 1} })
    s.close
  end

  it "asks the spans anew after an event and when a build places the matrix, never between", tags: "spans" do
    state = GridState.new
    state.span = tutorial_spans
    state.button = true
    side, s = matrix_app(state)
    s.driver.settle
    asked = side.spans_asked.size
    20.times { s.driver.advance(0.1) }
    matrix(s).get_bounding_box({21, 5})
    side.spans_asked.size.should eq asked
    state.span = ->(lens : UInt32, r : Int32, c : Int32) { 20 <= r <= 23 && 4 <= c <= 6 ? {20, 4, 23, 6} : nil.as({Int32, Int32, Int32, Int32}?) }
    matrix(s).get_bounding_box({21, 5}).should eq({ {20, 4}, {22, 6} }) # no event yet: the memo's
    matrix(s).adapter.not_nil!.cell_paint(3, 4).children[0].as(CrymbleUI::Button).on_click_callback.not_nil!.call
    matrix(s).get_bounding_box({21, 5}).should eq({ {20, 4}, {23, 6} }) # the event dropped it
    state.span = tutorial_spans
    rebuild(s)
    matrix(s).get_bounding_box({21, 5}).should eq({ {20, 4}, {22, 6} })
    s.close
  end

  it "keeps the spans after an event in which none of the app's code ran (the foreign side's 2)", tags: "spans" do
    state = GridState.new
    state.span = tutorial_spans
    state.button = true
    side, s = matrix_app(state)
    s.driver.settle
    matrix(s).get_bounding_box({21, 5}).should eq({ {20, 4}, {22, 6} })
    state.span = ->(lens : UInt32, r : Int32, c : Int32) { 20 <= r <= 23 && 4 <= c <= 6 ? {20, 4, 23, 6} : nil.as({Int32, Int32, Int32, Int32}?) }
    click = -> { matrix(s).adapter.not_nil!.cell_paint(3, 4).children[0].as(CrymbleUI::Button).on_click_callback.not_nil!.call }
    state.ran_nothing = true
    asked = side.spans_asked.size
    click.call
    matrix(s).get_bounding_box({21, 5}).should eq({ {20, 4}, {22, 6} }) # kept: nothing ran
    side.spans_asked.size.should eq asked
    state.ran_nothing = false
    click.call
    matrix(s).get_bounding_box({21, 5}).should eq({ {20, 4}, {23, 6} }) # an event that ran the app's code dropped it
    s.close
  end

  it "answers each matrix from its own spans", tags: "spans" do
    state = GridState.new
    state.span = tutorial_spans
    state.matrices = ["m", "n"] of String?
    side, s = matrix_app(state)
    s.driver.settle
    matrix(s).get_bounding_box({21, 5}).should eq({ {20, 4}, {22, 6} })
    n = s.driver.find("n").as(CrymbleUI::VirtualMatrix)
    n.get_bounding_box({21, 5}).should eq({ {21, 5}, {21, 5} })
    n.get_bounding_box({31, 5}).should eq({ {30, 4}, {32, 6} })
    s.close
  end

  it "refuses a span that does not hold its cell or lies past the counts, and an answer that does not decode: the app fails", tags: "spans" do
    none = nil.as({Int32, Int32, Int32, Int32}?)
    {
      {->(l : UInt32, r : Int32, c : Int32) { r == 3 && c == 4 ? {4, 4, 5, 4} : none }, nil, {3, 4},
       /cell \(3, 4\) answered the span \(4, 4\)-\(5, 4\), which does not hold it/},
      {->(l : UInt32, r : Int32, c : Int32) { r == 3 && c == 9 ? {3, 9, 3, 10} : none }, nil, {3, 9},
       /cell \(3, 9\) answered the span \(3, 9\)-\(3, 10\), past the matrix's 1000 x 10 cells/},
      {tutorial_spans, "tag", {3, 4}, /the span answer's tag is 2/},
      {tutorial_spans, "short", {3, 4}, /the span answer of 16 x 10 cells from \(0, 0\)/},
      {tutorial_spans, "tail", {3, 4}, /the span answer of 16 x 10 cells from \(0, 0\) ends after its cells: 1 bytes follow/},
      {tutorial_spans, "default", {3, 4}, /cell \(2, 2\) answered -1 1 1 1: a cell its default answers is -1 0 0 0/},
    }.each do |(f, fault, cell, message)|
      state = GridState.new
      state.span = f
      state.span_fault = fault
      side, s = matrix_app(state) # its first frame asks: crymbleui recovers from a frame that raises
      a = matrix(s).adapter.not_nil!
      refusals = CrymbleUIHost::GenApp.refusals
      expect_raises(CrymbleUIHost::Refusal, message) { a.cell_get_bounding_box(*cell) }
      CrymbleUIHost::GenApp.refusals.should eq refusals + 1 # the refusal poisons the app (a host's: HostApp)
      s.close
    end
  end

  it "answers overlapping spans as the foreign side gives them, as crymbleui takes a Crystal adapter's (it draws both), whatever was in view before", tags: "spans" do
    none = nil.as({Int32, Int32, Int32, Int32}?)
    {
      # inside one tile: (3, 4) claims (3, 5), which answers itself
      {->(l : UInt32, r : Int32, c : Int32) { r == 3 && c == 4 ? {3, 4, 4, 5} : none }, [{3, 4}, {3, 5}],
       [{ {3, 4}, {4, 5} }, { {3, 5}, {3, 5} }]},
      # across two tiles, the first kept before the second is asked, and the other way round
      {->(l : UInt32, r : Int32, c : Int32) { r == 15 && c == 4 ? {15, 4, 16, 4} : none }, [{15, 4}, {16, 4}],
       [{ {15, 4}, {16, 4} }, { {16, 4}, {16, 4} }]},
      {->(l : UInt32, r : Int32, c : Int32) { r == 15 && c == 4 ? {15, 4, 16, 4} : none }, [{16, 4}, {15, 4}],
       [{ {16, 4}, {16, 4} }, { {15, 4}, {16, 4} }]},
    }.each do |(f, cells, boxes)|
      state = GridState.new
      state.span = f
      side, s = matrix_app(state)
      a = matrix(s).adapter.not_nil!
      refusals = CrymbleUIHost::GenApp.refusals
      cells.map { |c| a.cell_get_bounding_box(*c) }.should eq boxes
      CrymbleUIHost::GenApp.refusals.should eq refusals
      s.close
    end
  end

  it "answers crymbleui's default for a cell outside the counts without asking: an empty matrix, its counts gone to 0 and back", tags: "spans" do
    state = GridState.new
    state.rows = 0
    state.span = tutorial_spans
    side, s = names(state)
    s.driver.settle
    a = matrix(s).adapter.not_nil!
    a.cell_get_bounding_box(0, 0).should eq({ {0, 0}, {0, 0} })
    a.cell_get_drag_bounding_box(0, 0).should eq({ {0, 0}, {0, 0} })
    a.cell_get_name(0, 0).should eq "0,0"
    a.cell_has_content?(0, 0).should be_true
    a.cell_get_header_info(0, 0).should be_nil
    a.cell_assign(0, 0, "x").should eq({0, 0})
    a.cell_move(0, 0, 1, 1).should eq({1, 1})
    a.cell_get_bounding_box(0, 10).should eq({ {0, 10}, {0, 10} }) # past the columns too
    {side.spans_asked.size, side.asked.size}.should eq({0, 0})
    state.rows = 1000
    rebuild(s)
    a = matrix(s).adapter.not_nil!
    a.cell_get_bounding_box(0, 5).should eq({ {0, 2}, {0, 5} })
    a.cell_get_name(3, 1).should eq "R3C1"
    asked = side.spans_asked.size
    a.cell_get_bounding_box(1000, 0).should eq({ {1000, 0}, {1000, 0} })
    a.cell_get_name(1000, 1).should eq "1000,1"
    state.rows = 0
    rebuild(s)
    a = matrix(s).adapter.not_nil!
    a.cell_get_bounding_box(0, 5).should eq({ {0, 5}, {0, 5} })
    {side.spans_asked.size, side.asked.size}.should eq({asked, 1})
    s.close
  end
end

# The rest of crymbleui's matrix adapter, derived whole ("The adapter", dump_format.md): each def by its form
private def names(state = GridState.new) : {GridSide, CrymbleUIHost::Session}
  state.answer = ->(lens : UInt32, name : String, r : CrymbleUIHost::Reader, w : CrymbleUIHost::Writer) do
    row, col = name == "cell_get_name" ? {r.i32, r.i32} : {-1, -1}
    row == 3 && (CrymbleUIHost::GridValue.write(w, "R#{row}C#{col}"); true)
  end
  matrix_app(state)
end

private def announce(s, id : String, k : Int32, *args) : Bytes
  calls = CrymbleUIHost::Calls.new(s.app.as(CrymbleUIHost::GenApp))
  w = CrymbleUIHost::Writer.new
  w.str(id)
  w.u32(Enc.dump.class_of(id == "label" ? "Text" : "VirtualMatrix").to_u32)
  found = calls.call(CrymbleUIHost::HandleCalls::FIND, w.to_slice.dup)
  found[0].should eq 1
  w = CrymbleUIHost::Writer.new
  w.io.write(found[1, 8])
  w.u32(k.to_u32)
  args.each { |a| w.i32(a) }
  calls.call(CrymbleUIHost::HandleCalls::ANNOUNCE, w.to_slice.dup)
end

# SPEC-OWNED ADAPTERS read by the host's derivation: one whose defs lack what the host derives from (each a fault,
# `strict: false` keeps them for the spec where the host's build fails on the first), one whose structure has a part
# crymbleui's has not, with its reader
module SpecFaultHeadless
  def row_count : Int32; 1; end
  def col_count : Int32; 1; end
  def get_frobs : Int32; 0; end
  def cell_tag(row, col : Int32) : String; ""; end
  def cell_note(row : Int32, col : Int32); ""; end
  def cell_tally(row : Int32, col : Int32) : Hash(String, Int32); {} of String => Int32; end
end

module SpecNoMore
end

class CrymbleUIHost::SpecFaultyGrid < CrymbleUIHost::GridAdapter
  adapter_defs(SpecFaultHeadless, SpecNoMore, strict: false)
end

module SpecFrobsHeadless
  def row_count : Int32; 0; end
  def col_count : Int32; 0; end
  def get_frobs : Int32; 0; end
end

class CrymbleUIHost::SpecFrobsGrid < CrymbleUIHost::GridAdapter
  include SpecFrobsHeadless
  getter frobs = 0

  private def read_get_frobs(r : Reader) : Bool
    f = r.i32
    (f != @frobs).tap { @frobs = f }
  end

  def read(bytes : Bytes) : Bool
    read_structure(bytes)
  end

  adapter_defs(SpecFrobsHeadless, SpecNoMore)
end

describe "the matrix adapter derived whole" do
  it "offers each public def of crymbleui's adapter by its form, every one named in the dump" do
    CrymbleUIHost::GridAdapter::ANSWER_DEFS.should eq ["start_frame", "cell_read", "cell_natural_size", "cell_assign",
                                                       "cell_has_content?", "cell_get_header_info", "cell_get_name",
                                                       "cell_highlight_alpha", "has_active_highlights?", "cell_move"]
    CrymbleUIHost::GridAdapter::SPAN_DEFS.should eq ["cell_get_bounding_box", "cell_get_drag_bounding_box"]
    CrymbleUIHost::GridAdapter::ANNOUNCE_DEFS.should eq ["invalidate_cell!", "invalidate_all!"]
    io = IO::Memory.new
    CrymbleUIHost::GridAdapter.grid_lines(io)
    named = io.to_s.lines.flat_map { |l| w = l.split(' '); w[0] == "skip" ? w[2].split('|') : [w[2]] }
    all = {{ (CrymbleUI::Widgets::VirtualMatrix::HeaderlessMatrixAdapter.methods + CrymbleUI::Widgets::VirtualMatrix::MatrixAdapter.methods).select { |m| m.visibility == :public && !m.name.ends_with?("=") }.map(&.name.stringify).uniq }}
    (all - named).should be_empty
    all.size.should be > 20
    io.to_s.should contain("const MatrixAdapter DEFAULT_ROW_HEIGHT f64 #{CrymbleUI::Widgets::VirtualMatrix::MatrixAdapter::DEFAULT_ROW_HEIGHT}")
    io.to_s.should contain("const MatrixAdapter DEFAULT_COLUMN_WIDTH f64 #{CrymbleUI::Widgets::VirtualMatrix::MatrixAdapter::DEFAULT_COLUMN_WIDTH}")
  end

  it "fails the host's build on a def it cannot derive, naming the def and what it lacks (a spec-owned adapter)" do
    CrymbleUIHost::GridAdapter::DEF_FAULTS.should be_empty
    CrymbleUIHost::SpecFaultyGrid::DEF_FAULTS.should eq [
      "crymbleui's matrix adapter def `get_frobs` is a structure def (no arguments, a value), and the host has no reader " +
      "for it: write `read_get_frobs` in matrix.cr (its part of the structure answer, host/docs/dump_format.md \"Matrices\")",
      "crymbleui's matrix adapter def `cell_tag`: its argument `row` has no type (the host derives its kind on the wire from it)",
      "crymbleui's matrix adapter def `cell_note`: it has arguments and no return type (the host derives its answer's kind from it)",
      "crymbleui's matrix adapter def `cell_tally`: its type Hash(String, Int32) has no kind on the wire (GridValue: Int32, " +
      "UInt8, Float64, Bool, String, an Array, Tuple or NamedTuple of them, a nilable one)",
    ]
  end

  it "reads the structure by its defs: a part crymbleui's adapter has not is read by its reader, in the dump's order" do
    CrymbleUIHost::GridAdapter::STRUCTURE_DEFS.should eq ["row_count", "col_count", "get_scrollorder", "get_sizes"]
    CrymbleUIHost::SpecFrobsGrid::STRUCTURE_DEFS.should eq ["row_count", "col_count", "get_frobs"]
    _, s = names
    g = CrymbleUIHost::SpecFrobsGrid.new(s.app.as(CrymbleUIHost::GenApp))
    w = CrymbleUIHost::Writer.new
    {3, 2, 7}.each { |v| w.i32(v) }
    g.read(w.to_slice.dup).should be_true
    {g.rows, g.cols, g.frobs}.should eq({3, 2, 7})
    g.read(w.to_slice.dup).should be_false
    w.u8(0_u8)
    expect_raises(CrymbleUIHost::Refusal, /the structure answer ends after its frobs: 1 bytes follow/) { g.read(w.to_slice.dup) }
    s.close
  end

  it "answers a def from the foreign side, crymbleui's default where it answers none, a def asked no more until a build places the matrix" do
    side, s = names
    s.driver.settle
    a = matrix(s).adapter.not_nil!
    a.cell_get_name(3, 1).should eq "R3C1"
    a.cell_get_name(4, 1).should eq "4,1" # its default: crymbleui's
    side.log.count("cell_get_name 0").should eq 2
    a.cell_get_name(3, 1).should eq "3,1" # none answered once: the def is crymbleui's until the next place
    a.cell_has_content?(3, 1).should be_true
    side.asked.should eq ["cell_get_name 0", "cell_get_name 0", "cell_has_content? 0"]
    rebuild(s)
    matrix(s).adapter.not_nil!.cell_get_name(3, 1).should eq "R3C1"
    side.asked.size.should eq 4
    s.close
  end

  it "asks a matrix the live build left out as the build that placed it, until the next build: then nothing crosses" do
    side, s = names
    s.driver.settle
    a = matrix(s).adapter.not_nil!
    side.state.matrices = [] of String?
    rebuild(s)
    asked = side.asked.size
    a.cell_get_name(3, 1).should eq "R3C1" # crymbleui may commit the left matrix's open edit now: its grid answers
    side.asked.size.should eq asked + 1
    cells, structures = side.cells_asked, side.structures_asked
    rebuild(s) # the foreign side drops that build's lenses: the adapter crosses no more
    a.cell_get_name(3, 1).should eq "3,1"
    a.cell_get_bounding_box(0, 1).should eq({ {0, 1}, {0, 1} })
    a.cell_paint(0, 1).should be_a(CrymbleUIHost::CellSlot)
    a.get_scrollorder[0].size.should eq 1000
    {side.asked.size, side.cells_asked, side.structures_asked}.should eq({asked + 1, cells, structures})
    s.close
  end

  it "answers crymbleui's default for a question the foreign side hands on to another grid's default (u8 2), and asks the def again" do
    state = GridState.new
    state.hand_row = 4
    side, s = names(state)
    s.driver.settle
    a = matrix(s).adapter.not_nil!
    a.cell_get_name(4, 1).should eq "4,1"
    a.cell_get_name(3, 1).should eq "R3C1"
    a.cell_get_name(4, 2).should eq "4,2"
    a.cell_get_name(3, 2).should eq "R3C2"
    side.log.count("cell_get_name 0").should eq 4
    s.close
  end

  it "answers each matrix from its own foreign grid: a def one leaves to its default the other still answers" do
    state = GridState.new
    state.matrices = ["m", "n"] of String?
    state.answer = ->(lens : UInt32, name : String, r : CrymbleUIHost::Reader, w : CrymbleUIHost::Writer) do
      lens == 1 && (CrymbleUIHost::GridValue.write(w, "n#{r.i32}.#{r.i32}"); true)
    end
    side, s = matrix_app(state)
    s.driver.settle
    matrix(s).adapter.not_nil!.cell_get_name(1, 2).should eq "1,2"
    s.driver.find("n").as(CrymbleUI::VirtualMatrix).adapter.not_nil!.cell_get_name(1, 2).should eq "n1.2"
    s.driver.find("n").as(CrymbleUI::VirtualMatrix).adapter.not_nil!.cell_get_name(2, 2).should eq "n2.2"
    side.asked.should eq ["cell_get_name 0", "cell_get_name 1", "cell_get_name 1"]
    s.close
  end

  it "refuses an answer that does not decode, that bytes follow, or with another tag, and fails the app" do
    {
      {"tail", /the answer of cell_get_name ends after its value: 1 bytes follow/},
      {"tag", /tag/},
      {"after none", /the answer of a default ends after its tag: 1 bytes follow/},
    }.each do |(fault, message)|
      state = GridState.new
      state.answer_fault = fault
      _, s = fault == "after none" ? matrix_app(state) : names(state)
      s.driver.settle
      expect_raises(CrymbleUIHost::Refusal, message) { matrix(s).adapter.not_nil!.cell_get_name(3, 1) }
      s.close
    end
    state = GridState.new
    state.answer = ->(lens : UInt32, name : String, r : CrymbleUIHost::Reader, w : CrymbleUIHost::Writer) do
      w.u8(1) # a string of one byte's length field: short
      true
    end
    _, s = matrix_app(state)
    s.driver.settle
    expect_raises(CrymbleUIHost::Refusal) { matrix(s).adapter.not_nil!.cell_get_name(3, 1) }
    s.close
  end

  it "asks a write after the cell's own events, moves the cursor where it answers, and asks the structure again, announcing it only when it changed" do
    state = GridState.new
    state.inputs = true
    state.answer = ->(lens : UInt32, name : String, r : CrymbleUIHost::Reader, w : CrymbleUIHost::Writer) do
      if name == "cell_assign"
        row, col, value = r.i32, r.i32, r.str
        state.rows += 5 if value.ends_with?("G")
        w.i32(row + 2); w.i32(col)
        true
      else
        false
      end
    end
    side, s = matrix_app(state)
    s.driver.settle
    a = matrix(s).adapter.not_nil!.as(CrymbleUIHost::GridAdapter)
    structures, announced = side.structures_asked, CrymbleUIHost::GridAdapter.announced
    s.driver.focus_cell("m", 1, 1)
    s.driver.type("Z")
    s.driver.press("Enter")
    side.log.should contain("cell_assign 0")
    side.log[..side.log.index!("cell_assign 0")].should contain("event") # the cell's own action before the write
    s.driver.cursor("m").should eq({3, 1})
    {side.structures_asked - structures, CrymbleUIHost::GridAdapter.announced - announced}.should eq({1, 0})
    s.driver.type("G")
    s.driver.press("Enter")
    {side.structures_asked - structures, CrymbleUIHost::GridAdapter.announced - announced}.should eq({2, 1})
    a.rows.should eq 1005
    s.close
  end

  it "asks a cell's move where a drag of it ends, the cursor where the answer says" do
    state = GridState.new
    moves = [] of {Int32, Int32, Int32, Int32}
    state.answer = ->(lens : UInt32, name : String, r : CrymbleUIHost::Reader, w : CrymbleUIHost::Writer) do
      if name == "cell_move"
        m = {r.i32, r.i32, r.i32, r.i32}
        moves << m
        w.i32(m[2]); w.i32(m[3] + 1)
        true
      else
        false
      end
    end
    side, s = matrix_app(state)
    s.driver.settle
    structures = side.structures_asked
    s.driver.drag_cell("m", 1, 1, onto: {"m", 2, 2})
    moves.should eq [{1, 1, 2, 2}]
    s.driver.cursor("m").should eq({2, 3})
    side.structures_asked.should eq structures + 1
    s.close
  end

  it "asks the structure again when crymbleui reads the sizes first after an announcement (its auto-size handover)" do
    state = GridState.new
    state.sizes = Array.new(1000, 2.0) # the foreign side answers the sizes: crymbleui's default (which reads the order) is not asked
    side, s = matrix_app(state)
    s.driver.settle
    a = matrix(s).adapter.not_nil!.as(CrymbleUIHost::GridAdapter)
    structures = side.structures_asked
    state.rows = 1200
    state.sizes = Array.new(1200, 3.0)
    announce(s, "m", 1).should eq Bytes[1] # invalidate_all!
    a.get_sizes[0].should eq Array.new(1200, 3.0)
    side.structures_asked.should eq structures + 1
    a.get_scrollorder[0].size.should eq 1200
    side.structures_asked.should eq structures + 1 # once
    s.close
  end

  it "announces through a matrix's handle: a cell drops the spans, the structure is asked again when crymbleui next reads it" do
    state = GridState.new
    side, s = matrix_app(state)
    s.driver.settle
    a = matrix(s).adapter.not_nil!.as(CrymbleUIHost::GridAdapter)
    structures, announced = side.structures_asked, CrymbleUIHost::GridAdapter.announced
    state.rows = 1200
    announce(s, "m", 1).should eq Bytes[1] # invalidate_all!
    side.structures_asked.should eq structures # not inside the call that announced
    CrymbleUIHost::GridAdapter.announced.should eq announced + 1
    s.driver.settle
    side.structures_asked.should eq structures + 1
    a.rows.should eq 1200
    announce(s, "m", 0, 3, 4).should eq Bytes[1] # invalidate_cell!(3, 4)
    side.structures_asked.should eq structures + 1
    announce(s, "label", 1).should eq Bytes[0] # no matrix: nothing announced
    expect_raises(CrymbleUIHost::Refusal, /announcement invalidate_cell!: 4 bytes follow its arguments/) { announce(s, "m", 0, 3, 4, 5) }
    expect_raises(CrymbleUIHost::Refusal, /no announcement 2/) { announce(s, "m", 2) }
    s.close
  end

  it "keeps the structure it read while the foreign side changes it unannounced, as crymbleui does, until a build places the matrix" do
    state = GridState.new
    side, s = matrix_app(state)
    s.driver.settle
    a = matrix(s).adapter.not_nil!.as(CrymbleUIHost::GridAdapter)
    state.rows = 1300
    5.times { s.driver.advance(0.1) }
    a.rows.should eq 1000
    rebuild(s)
    matrix(s).adapter.not_nil!.as(CrymbleUIHost::GridAdapter).rows.should eq 1300
    s.close
  end
end

# THE PER-FRAME DEFS against a Crystal twin: a highlight fading over 3 s on the headless clock (as overlay_time_spec's
# adapter), `cell_read` the cell's text, `start_frame` counted - answered by the foreign side, or by the twin itself
FADE = 3.0

def fade_alpha(deadline : Time::Instant?) : UInt8
  deadline || return 0_u8
  remaining = (deadline - CrymbleUI::Clock.now).total_seconds
  remaining <= 0 ? 0_u8 : (255.0 * remaining / FADE).clamp(0.0, 255.0).to_u8
end

class FrameTwin
  include CrymbleUI::Widgets::VirtualMatrix::HeaderlessMatrixAdapter
  getter log = [] of String
  property deadline : Time::Instant? = nil
  property read_cells = [] of {Int32, Int32, String}

  def row_count : Int32
    1000
  end

  def col_count : Int32
    10
  end

  def cell_paint(row : Int32, col : Int32) : CrymbleUI::Widget
    CrymbleUI::Text.new("#{row}.#{col}")
  end

  def start_frame : Nil
    @log << "start_frame"
  end

  def cell_read(row : Int32, col : Int32) : String
    @log << "cell_read"
    "#{row}.#{col}"
  end

  def has_active_highlights? : Bool
    @log << "has_active_highlights?"
    (d = @deadline) ? d > CrymbleUI::Clock.now : false
  end

  def cell_highlight_alpha(row : Int32, col : Int32) : UInt8
    @log << "cell_highlight_alpha"
    row == 5 && col == 3 ? fade_alpha(@deadline) : 0_u8
  end
end

class FrameTwinApp < CrymbleUI::App
  getter adapter = FrameTwin.new

  def build : CrymbleUI::Widget
    window("M", 600, 400) do
      vstack do
        text("plain", id: "label")
        expanded { widget(CrymbleUI::VirtualMatrix.new(adapter: @adapter, id: "m")) }
      end
    end
  end
end

PER_FRAME = ["start_frame", "cell_read", "has_active_highlights?", "cell_highlight_alpha"]

# The foreign side answering the four as FrameTwin does (its highlight's deadline in `deadline`)
private def frames(state = GridState.new, deadline = [nil] of Time::Instant?, reads = [] of {Int32, Int32})
  state.answer = ->(lens : UInt32, name : String, r : CrymbleUIHost::Reader, w : CrymbleUIHost::Writer) do
    case name
    when "start_frame" then true
    when "cell_read"
      row, col = r.i32, r.i32
      reads << {row, col}
      CrymbleUIHost::GridValue.write(w, "#{row}.#{col}")
      true
    when "has_active_highlights?"
      d = deadline[0]
      w.bool(d ? d > CrymbleUI::Clock.now : false)
      true
    when "cell_highlight_alpha"
      row, col = r.i32, r.i32
      w.u8(row == 5 && col == 3 ? fade_alpha(deadline[0]) : 0_u8)
      true
    else false
    end
  end
  matrix_app(state)
end

# the count of each per-frame def in `log` since `from`
private def counted(log : Array(String), from : Int32) : Array(Int32)
  PER_FRAME.map { |d| log[from..].count { |l| l == d || l == "#{d} 0" } }
end

describe "the per-frame defs" do
  it "asks each as crymbleui asks a Crystal adapter's, answered: idle, scrolled, a highlight fading on the clock" do
    deadline = [nil] of Time::Instant?
    side, s = frames(deadline: deadline)
    twin = FrameTwinApp.new
    d = CrymbleUI::Testing::Driver.new(twin, 600, 400)
    steps = [
      {"settle", ->(dr : CrymbleUI::Testing::Driver) { dr.settle }},
      {"idle", ->(dr : CrymbleUI::Testing::Driver) { 5.times { dr.advance(0.016) } }},
      {"wheel", ->(dr : CrymbleUI::Testing::Driver) { dr.wheel("m", -1.0) }},
      {"fade", ->(dr : CrymbleUI::Testing::Driver) { 10.times { dr.advance(0.05) } }},
      {"over", ->(dr : CrymbleUI::Testing::Driver) { dr.advance(FADE) }},
      {"after", ->(dr : CrymbleUI::Testing::Driver) { 3.times { dr.advance(0.016) } }},
    ]
    counts = [] of {String, Array(Int32), Array(Int32)}
    steps.each do |(name, step)|
      if name == "fade"
        # a cell changed: its highlight starts, announced on the cell (crymbleui's `invalidate_cell!`)
        deadline[0] = CrymbleUI::Clock.now + FADE.seconds
        twin.adapter.deadline = deadline[0]
        matrix(s).adapter.not_nil!.invalidate_cell!(5, 3)
        twin.adapter.invalidate_cell!(5, 3)
      end
      a, b = side.log.size, twin.adapter.log.size
      step.call(s.driver)
      step.call(d)
      counts << {name, counted(side.log, a), counted(twin.adapter.log, b)}
    end
    counts.each { |(name, foreign, crystal)| {name, foreign}.should eq({name, crystal}) }
    counts.find! { |c| c[0] == "idle" }[1].should eq [0, 0, 5, 0]       # an idle frame: one question
    counts.find! { |c| c[0] == "fade" }[1][3].should be > 10 * 2 * 10   # every visible cell's alpha, twice a frame
    counts.find! { |c| c[0] == "after" }[1].should eq [0, 0, 3, 0]
    s.close
  end

  it "reads the alpha the foreign side answers at the clock's time, the same the twin draws" do
    deadline = [nil] of Time::Instant?
    _, s = frames(deadline: deadline)
    s.driver.settle
    deadline[0] = CrymbleUI::Clock.now + FADE.seconds
    a = matrix(s).adapter.not_nil!
    s.driver.advance(1.0)
    a.has_active_highlights?.should be_true
    a.cell_highlight_alpha(5, 3).should eq fade_alpha(deadline[0])
    a.cell_highlight_alpha(5, 3).should be < 255_u8
    a.cell_highlight_alpha(5, 4).should eq 0_u8
    s.driver.advance(FADE)
    a.has_active_highlights?.should be_false
    s.close
  end

  it "reads cell_read's answer, the cell's shown text, for each visible cell after an announcement" do
    reads = [] of {Int32, Int32}
    side, s = frames(reads: reads)
    s.driver.settle
    reads.clear
    matrix(s).adapter.not_nil!.invalidate_cell!(5, 3)
    s.driver.advance(0.016)
    reads.should contain({5, 3})
    matrix(s).adapter.not_nil!.cell_read(5, 3).should eq s.driver.cell_text("m", 5, 3)
    s.close
  end

  it "asks a def the foreign side leaves to its default once, then none until a build places the matrix again" do
    side, s = matrix_app
    s.driver.settle
    10.times { s.driver.advance(0.016) }
    wheel(s, -1.0)
    wheel(s, -1.0)
    counted(side.log, 0).should eq [1, 1, 1, 0] # no highlight: crymbleui never asks an alpha
    rebuild(s)
    s.driver.advance(0.016)
    counted(side.log, 0).should eq [2, 2, 2, 0]
    s.close
  end

  it "answers crymbleui's default for an empty matrix without asking its cells" do
    state = GridState.new
    state.rows = 0
    side, s = frames(state)
    s.driver.settle
    s.driver.advance(0.016)
    matrix(s).adapter.not_nil!.cell_read(0, 0).should eq ""
    matrix(s).adapter.not_nil!.cell_highlight_alpha(0, 0).should eq 0_u8
    side.log.count("cell_read 0").should eq 0
    side.log.count("cell_highlight_alpha 0").should eq 0
    s.close
  end

  it "refuses a per-frame answer that does not decode, naming the def, and fails the app" do
    {
      {"has_active_highlights?", /the answer of has_active_highlights\? ends after its value: 1 bytes follow/},
      {"cell_highlight_alpha", /the answer of cell_highlight_alpha ends after its value: 1 bytes follow/},
      {"cell_read", /the answer of cell_read ends after its value: 1 bytes follow/},
      {"start_frame", /the answer of start_frame ends after its value: 1 bytes follow/},
    }.each do |(name, message)|
      state = GridState.new
      state.answer_fault = "tail"
      deadline = [nil] of Time::Instant?
      _, s = frames(state, deadline)
      deadline[0] = CrymbleUI::Clock.now + FADE.seconds
      a = matrix(s).adapter.not_nil!
      refusals = CrymbleUIHost::GenApp.refusals
      expect_raises(CrymbleUIHost::Refusal, message) do
        case name
        when "has_active_highlights?" then a.has_active_highlights?
        when "cell_highlight_alpha"   then a.cell_highlight_alpha(5, 3)
        when "cell_read"              then a.cell_read(5, 3)
        else                               a.start_frame
        end
      end
      CrymbleUIHost::GenApp.refusals.should eq refusals + 1
      s.close
    end
  end
end

# THE TWINS of rust/ports/tests/matrix.rs's "a matrix that leaves with an open edit": a Crystal adapter's commit, made
# as the matrix leaves for good, reaches the adapter that was edited; the Rust tests expect these lines
class LeavingTwin
  include CrymbleUI::Widgets::VirtualMatrix::HeaderlessMatrixAdapter
  getter writes : Array(String)

  def initialize(@name : String, @writes = [] of String)
  end

  def row_count : Int32
    20
  end

  def col_count : Int32
    4
  end

  def cell_paint(row : Int32, col : Int32) : CrymbleUI::Widget
    CrymbleUI::TextInput.new(value: "#{@name}#{row}.#{col}", mode: CrymbleUI::TextInputMode::QuickEntry) { |_| }
  end

  def cell_assign(row : Int32, col : Int32, value : String) : Tuple(Int32, Int32)
    @writes << "#{@name} (#{row},#{col}) #{value}"
    {row, col}
  end
end

class LeaveTwin < CrymbleUI::App
  getter a = LeavingTwin.new("a")
  getter b = LeavingTwin.new("b")
  state show_a : Bool = true

  def initialize(@two : Bool, @timer : Bool)
  end

  def on_start
    after(1.second) { self.show_a = false } if @timer
  end

  def build : CrymbleUI::Widget
    window("L", 600, 400) do
      vstack do
        button("Hide", id: "hide") { self.show_a = false }
        expanded { widget(CrymbleUI::VirtualMatrix.new(adapter: @a, id: "ma")) } if show_a
        expanded { widget(CrymbleUI::VirtualMatrix.new(adapter: @b, id: "mb")) } if @two
      end
    end
  end
end

private def leave_act(s, verb : String, target = "", arg = "")
  case verb
  when "click"   then s.act(1, target, Bytes.empty)
  when "type"    then s.act(2, target, arg.to_slice)
  when "advance" then s.act(5, "", CrymbleUIHost::Session.f64_bytes(arg.to_f))
  when "rebuild" then s.act(6, "", Bytes.empty)
  end
end

describe "a matrix that leaves with an open edit (the Crystal twins)" do
  it "commits it to the adapter edited, one matrix and two" do
    {false => "a (6,2) TYPED", true => "a (2,2) TYPED"}.each do |two, want|
      app = LeaveTwin.new(two, true)
      s = CrymbleUIHost::Session.new(app)
      leave_act(s, "click", "ma")
      leave_act(s, "type", "ma", "TYPED")
      leave_act(s, "advance", "", "2.0")
      leave_act(s, "advance", "", "0.016")
      {app.a.writes, app.b.writes}.should eq({[want], [] of String})
      s.close
    end
  end

  it "commits each edit to its adapter when the matrix leaves and returns in the next build" do
    {false => "a (6,2)", true => "a (2,2)"}.each do |two, at|
      app = LeaveTwin.new(two, false)
      s = CrymbleUIHost::Session.new(app)
      %w(ONE TWO).each do |text|
        leave_act(s, "click", "ma")
        leave_act(s, "type", "ma", text)
        app.show_a = false
        leave_act(s, "rebuild")
        app.show_a = true
        leave_act(s, "rebuild")
        leave_act(s, "advance", "", "0.016")
      end
      {app.a.writes, app.b.writes}.should eq({["#{at} ONE", "#{at} TWO"], [] of String})
      s.close
    end
  end

  it "commits an edit open when the app ends" do
    {false => "a (6,2) END", true => "a (2,2) END"}.each do |two, want|
      app = LeaveTwin.new(two, false)
      s = CrymbleUIHost::Session.new(app)
      leave_act(s, "click", "ma")
      leave_act(s, "type", "ma", "END")
      s.close
      {app.a.writes, app.b.writes}.should eq({[want], [] of String})
    end
  end
end
