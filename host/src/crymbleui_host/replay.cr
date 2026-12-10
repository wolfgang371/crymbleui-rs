require "./derive"
require "./handles"
require "./binding"

# THE REPLAY: one encoded build replayed into crymbleui's real builders inside `App#build`, a
# call into its def (a paint list: foreign_widget.cr's PaintReplay). Every stream is checked whole before anything of it runs
# (derive.cr writes both passes from the same reading), so a stream that does not decode is a Refusal and builds
# nothing; what crymbleui itself refuses while building raises as it does for a Crystal app. Either way the build
# raises out of `App#build` and the app keeps the tree it shows.
#
# THE BUILD STREAM (docs/dump_format.md, "The streams"): one root element. An element is its u16 op, its required
# arguments in order, then setters - u8 slot (the parameter's index; a typed block's slot is the parameter count) and
# the value - until 0xFF, then its block: children (elements until u16 0xFFFF) or a block's value (`ret:`).
module CrymbleUIHost
  # The Procs a replay hands crymbleui for a typed block or a Proc-typed argument: each fires its slot with the
  # payload crymbleui calls it with. The includer says which build a slot belongs to and where it fires.
  module Slots
    def action_proc(gen, slot : UInt32, t : P.class) forall P
      {% begin %}
        {% ins = P.type_vars[0].type_vars %}
        ->({{ins.map_with_index { |x, k| "a#{k}__ : #{x}".id }.splat}}) { fire_slot(gen, slot{% for x, k in ins %}, a{{k}}__{% end %}); nil }
      {% end %}
    end

    # The payload by the block's declared types, in order; a cell's action first names its cell's id and its action's
    # slot in the cell (host/docs/dump_format.md, "Matrices")
    private def encode_payload(w : Writer, payload : T, cell : CellOrigin? = nil, slot = 0_u32) : Bytes forall T
      w.clear
      cell.try &.write_head(w, slot)
      {% for i in 0...T.size %}
        Wire.write(w, payload[{{i}}], {{T.type_vars[i]}})
      {% end %}
      w.to_slice
    end
  end

  # The app whose build is the foreign side's
  class GenApp < App
    include ElementReplay
    include Builders
    include Composites
    include Slots
    include WidgetDrags
    include Bindings

    # The event slots of the matrices' cells (host/docs/dump_format.md, "Matrices"): a cell's action, cells that left
    CELL       = 0x4000_0000_u32
    CELLS_LEFT = 0x4000_0001_u32
    # The event of the hooks crymbleui no longer holds (host/docs/dump_format.md, "Hooks")
    HOOKS_LEFT = 0x4000_0002_u32

    getter foreign : Foreign
    # the build whose actions fire: the last one that replayed whole (a refused build's never become live)
    getter generation = 0
    @attempt = 0
    @payload = Writer.new
    # the matrices' adapters, kept across builds by the matrix's id and its place among those of that id
    @grids = {} of {String?, Int32} => GridAdapter
    @placed = [] of {String?, Int32}
    # the adapters of the matrices the live build left out: crymbleui may still ask them while it lets them go (it
    # commits an open edit as it disposes the old tree), and the foreign side answers from the build they were placed
    # in until the next build, which unbinds them
    @left = [] of GridAdapter
    # the cell whose element is replayed now (its actions are that cell's; nil for one without), whether one is, its
    # reader and its container
    @cell : CellOrigin? = nil
    @in_cell = false
    @cell_reader = Reader.new(Bytes.empty)
    @cell_slot = CellSlot.new
    # the handle tables (handles.cr): the live generation's, and the one the replay of a build fills (each made at its
    # first handle); the class of each handle the build's check counted
    @handles : HandleTable? = nil
    @building : HandleTable? = nil
    @checked = [] of Int32
    # the timers answered to the foreign side (`every`'s), each under a handle of the host's own: what crosses, so a
    # handle names a timer of this app and of the scheduler that runs it. Handles are unique in the process: an ended
    # app's names none of a later one's
    @answered = {} of UInt32 => Timer
    @@timer_handles = 0_u32
    # THE HOOK SPACE (a statement's block, host/docs/dump_format.md "Hooks"): the slot of each hook crymbleui keeps as
    # the app's, by the app's field that holds it (one each: set again, the old one is left); the slots of the hooks the
    # build being replayed handed elsewhere (a panel's), those of the live build, and the slots left since the last tell
    @app_hooks = {} of String => UInt32
    @building_hooks = [] of UInt32
    @live_hooks = [] of UInt32
    @left_hooks = [] of UInt32
    # whether a build of this app placed a hook: an app without statements does no hook bookkeeping
    @any_hooks = false
    # the composites the stream being checked is inside (a composite's own build has no statement)
    @composing = 0
    # the reader of a function's answer
    @answer_reader = Reader.new(Bytes.empty)
    # whether the foreign side answers the background: until it answers none
    @background = true

    def initialize(@foreign : Foreign)
      super()
      @cell_reader = Reader.new(Bytes.empty, @foreign)
      @payload.drags = self # an on_drop's payload: a widget drag crosses by its handle
    end

    # Keep a timer answered to the foreign side: its handle
    def answer(t : Timer) : UInt32
      @answered[h = (@@timer_handles &+= 1)] = t
      h
    end

    # The timer answered under `handle` - taken out when the def called on it ends it (`ends`: it crosses back no more)
    # -; nil when this app answered none under it
    def answered(handle : UInt32, ends : Bool) : Timer?
      ends ? @answered.delete(handle) : @answered[handle]?
    end

    # Statements (the app's: Crystal's `App#build` may write `on_closed` before and after its window) and unplaced
    # elements (Crystal's `item = Button.new(..)` there: placed nowhere, no root), ONE root element among them, then, after WRITES (only when there are any), the writes through the build's handles: nothing else.
    # A build with no statement and no write reads as one root and its end: what follows the root costs nothing then
    def build : Widget
      @left.each(&.unbind) # the foreign side drops their build's lenses with this build
      @left.clear
      bytes = Global.building { @foreign.build_bytes }
      r = Reader.new(bytes, @foreign)
      r.drags = self
      @checked.clear
      @composing = 0
      binds_begin
      r.refuse("an empty build: a build's root is a widget") if bytes.empty?
      op = r.u16.to_i32
      while statement(op) || unplaced_op(op)
        check_element(op, r, 1) # inside the app's build, as one in a block
        r.refuse("statements and unplaced elements, then no root element: a build needs a root; an unplaced element is none") if r.done?
        op = r.u16.to_i32
      end
      check_element(op, r, 0)
      until r.done?
        op = r.u16.to_i32
        if op == WRITES
          r.refuse("u16 0xFFFF and no write after it: a build's writes follow it, and it is sent only before writes") if r.done?
          until r.done?
            check_write(r)
          end
        elsif op == BINDS
          check_binds(r)
        elsif statement(op) || unplaced_op(op)
          check_element(op, r, 1)
        else
          # Crystal compiles a second window and keeps the one its build answers; a foreign build answers no element
          r.refuse("a second root element (#{element_name(op) || "op #{op}"}) after the build's root: a build has one " \
                   "root, statements may follow it")
        end
      end
      binds_end(r)
      @attempt += 1
      @placed.clear
      @building = nil
      binds_replay(bytes)
      r = Reader.new(bytes)
      r.drags = self
      root = nil
      until root
        op = r.u16.to_i32
        w = replay_element(op, r)
        root = w unless unplaced_op(op) # a statement or an unplaced element before the root placed none
      end
      until r.done?
        op = r.u16.to_i32
        if op == WRITES
          until r.done?
            replay_write(r)
          end
        elsif op == BINDS
          skip_binds(r) # read where each place is replayed
        else
          replay_element(op, r) # a statement after the root: it places none
        end
      end
      @generation = @attempt
      @handles = @building # the build went live: its table replaces the live one
      @building = nil
      binds_live
      @grids.reject! { |key, a| !@placed.includes?(key) && (@left << a; true) } # a matrix the build left out leaves for good
      went_live_hooks if @any_hooks
      root
    end

    # The build went live: the hooks the last build handed its widgets (a panel's) are left with them, its own are
    # live; the foreign side is told every hook left since the last tell, in one event (none when none left). Those a
    # replay that raised handed out join this build's: left with it
    private def went_live_hooks : Nil
      @left_hooks.concat(@live_hooks)
      @live_hooks, @building_hooks = @building_hooks, @live_hooks
      @building_hooks.clear
      return if @left_hooks.empty?
      left = @left_hooks.dup
      @left_hooks.clear
      hooks_left(left)
    end

    # Hooks crymbleui no longer holds: their slots, in one event, for the foreign side to free their blocks
    def hooks_left(slots : Array(UInt32)) : Nil
      @payload.clear
      @payload.u32(slots.size.to_u32)
      slots.each { |s| @payload.u32(s) }
      @foreign.event(HOOKS_LEFT, @payload.to_slice)
    end

    # A statement's block was handed to crymbleui as `hook`: the app's when one of the app's fields now holds it (the
    # hook that field held before is left), else a widget's (a panel's), left when the next build goes live. Read from
    # crymbleui's own effect, not from its rule: `on_closed` inside a `window_panel` block is the panel's, inside a
    # stack inside it the app's (`App#on_closed` looks at the direct container)
    def hook_placed(slot : UInt32, hook : P) : Nil forall P
      @any_hooks = true
      if field = app_field_holding(hook)
        @app_hooks[field]?.try { |old| @left_hooks << old }
        @app_hooks[field] = slot
      else
        @building_hooks << slot
      end
    end

    # The name of the app's field that holds `hook` (one whose type can hold a `P`), else nil
    private def app_field_holding(hook : P) : String? forall P
      {% begin %}
        {% for v in @type.instance_vars %}
          {% if v.type == P || (v.type.union? && v.type.union_types.includes?(P)) %}
            return {{v.name.stringify}} if @{{v.name}} == hook
          {% end %}
        {% end %}
      {% end %}
      nil
    end

    # The hooks crymbleui holds now (the specs read how many): the app's and the live build's
    def live_hooks : Int32
      @app_hooks.size + @live_hooks.size
    end

    # Hook `slot` of statement `name` fired: it belongs to no build (crymbleui calls only what it holds), so no
    # generation is checked - but it must be one the host holds as crymbleui's (the app's, or the live build's or the
    # one being replayed): one the host let go means crymbleui kept the block where `hook_placed` does not look, and the
    # foreign side freed it. Refused naming it (an app with a host is poisoned by it)
    def fire_hook(name : String, slot : UInt32, *payload) : Nil
      unless @app_hooks.has_value?(slot) || @live_hooks.includes?(slot) || @building_hooks.includes?(slot)
        refused(ex = Refusal.new("crymbleui ran hook 0x#{slot.to_s(16)} (#{name}), which the host let go: crymbleui keeps that " \
                                 "statement's block where the host does not look (it takes a hook for the app's only while a " \
                                 "field of the App of the hook's Proc type holds it, GenApp#app_field_holding; any other for its " \
                                 "build's widgets', let go with that build)"))
        raise ex
      end
      request_rebuild if app_event(slot, encode_payload(@payload, payload))
    end

    # A statement `name` in the stream being checked at `depth`: it places no widget, so it is no build's root and no
    # cell; refused in a matrix's cell (its block would outlive the cell's making in an order crymbleui does not keep),
    # and inside a composite (what a composite's own build writes: a crymbleui container class has no `on_closed`, the
    # App has)
    private def check_statement(name : String, r : Reader, depth : Int32) : Nil
      if depth == 0
        r.refuse(@in_cell ? "a statement (#{name}) as a matrix's cell: a cell is one widget" : "a statement (#{name}) as the build's root: a build's root is a widget")
      end
      r.refuse("a statement (#{name}) in a matrix's cell: a cell is made when crymbleui asks, outside its build") if @in_cell
      r.refuse("a statement (#{name}) inside a composite: crymbleui's composite (a container class's `build`) has no #{name}; write it in the app's build") if @composing > 0
    end

    # An element whose block's value is one widget (`ret:el`: an unplaced element, placed nowhere) in the stream being
    # checked: refused in a matrix's cell - its widget lives as long as a build (the build's table holds it), and a cell
    # is made when crymbleui asks, outside every build
    private def check_unplaced(name : String, r : Reader) : Nil
      r.refuse("an unplaced element (#{name}) in a matrix's cell: its widget lives as long as a build, and a cell is made when crymbleui asks, outside its build") if @in_cell
    end

    # The check pass enters a composite's children (its own build), and leaves them
    private def composite_entered : Nil
      @composing += 1
    end

    private def composite_left : Nil
      @composing -= 1
    end

    # A function's slot in the stream being checked: refused in a matrix's cell (a cell's table keeps actions only)
    private def check_function(r : Reader) : Nil
      r.refuse("a function argument in a matrix's cell: a cell keeps actions only") if @in_cell
      r.u32
    end

    # The Proc a replay hands crymbleui for a function argument of type `P`: it asks the foreign side for the answer to
    # its arguments, as long as its build is live
    def function_proc(gen, slot : UInt32, t : P.class) forall P
      {% begin %}
        {% ins = P.type_vars[0].type_vars %}
        ->({{ins.map_with_index { |x, k| "a#{k}__ : #{x}".id }.splat}}) { answer_slot(gen, slot, {{P.type_vars[1]}}{% for x, k in ins %}, a{{k}}__{% end %}) }
      {% end %}
    end

    # The foreign side's answer of function `slot` of build `gen` to `payload`, read as an `R`: an older build's is
    # refused (no build's function is asked once its build is replaced: crymbleui carries none), and an answer that
    # does not decode, or holds more, is refused naming the slot
    def answer_slot(gen, slot : UInt32, answer : R.class, *payload) : R forall R
      raise Refusal.new("a function of a matrix's cell asked: not offered") if gen.is_a?(CellOrigin)
      raise Refusal.new("a function of build #{gen} asked while build #{@generation} is live") unless gen == @generation
      bytes = @foreign.answer(slot, encode_payload(@payload, payload))
      r = @answer_reader.reset(bytes)
      begin
        Wire.check(r, R)
        r.refuse("#{r.remaining} bytes follow it") unless r.done?
      rescue ex : Refusal
        refused(ex = Refusal.new("the answer of function slot #{slot}: #{ex.message}"))
        raise ex
      end
      Wire.read(r.reset(bytes), R)
    end

    # The window's background, asked every frame as crymbleui asks an app: the foreign side's answer; one that answers
    # none keeps crymbleui's default and is asked no more. An answer that does not decode, or holds more, is refused
    def app_background_color : Color?
      return super unless @background
      bytes = @foreign.background
      if bytes.empty?
        @background = false
        return super
      end
      r = @answer_reader.reset(bytes)
      begin
        Wire.check(r, Color?)
        r.refuse("#{r.remaining} bytes follow it") unless r.done?
      rescue ex : Refusal
        refused(ex = Refusal.new("the answer of app_background_color: #{ex.message}"))
        raise ex
      end
      Wire.read(r.reset(bytes), Color?)
    end

    # A refusal outside a build: an answer, a hook (an app with a host is poisoned by it: HostApp)
    protected def refused(ex : Exception) : Nil
    end

    # A write after the root: a handle of the build, a property of its class, the value
    private def check_write(r : Reader) : Nil
      i = r.u32
      p = r.u32
      r.refuse("a write through handle #{i}: the build made #{@checked.size} handles") unless i < @checked.size
      r.refuse("a write of property #{p}: the vocabulary has #{Props::COUNT}") unless p < Props::COUNT
      r.refuse("a write of #{Props.name(p.to_i32)} through handle #{i}, which is not of its class") unless Props.within?(@checked[i], Props::CLASS[p])
      Props.check(p.to_i32, r)
    end

    # A write after the root, into the widget the build's handle names
    private def replay_write(r : Reader) : Nil
      i = r.u32
      Props.write(@building.not_nil![i].not_nil!, r.u32.to_i32, r)
    end

    # An element of op `op` with the handle slot closed in the stream being checked
    private def check_handle(op : Int32, r : Reader) : Nil
      r.refuse("a handle in a matrix's cell: a cell is made when crymbleui asks, outside its build") if @in_cell
      @checked << Props.of_element(op)
    end

    # The replay made an element with the handle slot: it enters the build's table
    private def handle_made(w : Widget) : Nil
      (@building ||= HandleTable.new).add(w)
    end

    # `find` (the handle call): the live tree's widget of `id` when it is of class `c` - its place in the live table
    # (added once), under the live generation
    def find_handle(id : String, c : Int32, w__ : Writer) : Nil
      found = if (x = find(id)) && Props.is?(x, c)
                {@generation.to_u32, (@handles ||= HandleTable.new).add(x)}
              end
      HandleCalls.write_found(w__, found)
    end

    # `root` (the handle call): the live tree's root - in `build` the last build's, as crymbleui's `@root` is there -,
    # its place in the live table, under the live generation; none before a build is live
    def root_handle(w__ : Writer) : Nil
      found = @root.try { |r| {@generation.to_u32, (@handles ||= HandleTable.new).add(r)} }
      HandleCalls.write_found(w__, found)
    end

    # `hovered_widget` (the handle call): crymbleui's `App#hovered_widget`, the live tree's widget under the pointer - in
    # `build` the last build's, as crymbleui's is there -, its place in the live table (a widget the build entered, by
    # `.handle()` or its user data, answers the place the build gave it), under the live generation; none when the
    # pointer is over nothing (or nowhere yet)
    def hovered_handle(w__ : Writer) : Nil
      found = hovered_widget.try { |h| {@generation.to_u32, (@handles ||= HandleTable.new).add(h)} }
      HandleCalls.write_found(w__, found)
    end

    # `find_all` (the handle call): crymbleui's `Widget#find_all` on the widget of handle (`gen`, `i`) with the class test
    # of `c` - the receiver itself first when it is one -, each at its place in the live table; none through an
    # invalid handle
    def find_all_handles(gen : UInt32, i : UInt32, c : Int32, w__ : Writer) : Nil
      places = [] of UInt32
      if from = live_widget(gen, i)
        table = @handles.not_nil!
        from.find_all { |x| Props.is?(x, c) }.each { |x| places << table.add(x) }
      end
      HandleCalls.write_all(w__, places)
    end

    # The widget of handle (`gen`, `i`) when it is live and of class `c`, else nil: another generation's, a place the
    # table has not (a handle of another app, say), a widget out of the live tree, another class
    def handle_widget(gen : UInt32, i : UInt32, c : Int32) : Widget?
      live_widget(gen, i).try { |w| w if Props.is?(w, c) }
    end

    # The widget of handle (`gen`, `i`) when it lives, of any class
    private def live_widget(gen : UInt32, i : UInt32) : Widget?
      return nil unless gen == @generation.to_u32
      return nil unless (t = @handles) && (w = t[i])
      w if t.live?(w)
    end

    # The adapter of the matrix of handle (`gen`, `i`) when it lives and its grid is the foreign side's
    def matrix_adapter(gen : UInt32, i : UInt32) : GridAdapter?
      live_widget(gen, i).try(&.as?(::CrymbleUI::VirtualMatrix)).try(&.adapter.as?(GridAdapter))
    end

    # The container an unplaced element is made in (Builders#unplaced): the cells' slot, which adopts nothing
    private def nowhere : Widget
      @cell_slot
    end

    # The build made `w` unplaced: its handles are valid while the build is live, as those of its tree's widgets
    private def unplaced_made(w : Widget) : Nil
      (@building ||= HandleTable.new).unplaced(w)
    end

    # A widget drag in the build being checked (WidgetDrags; a cell's reader has none: refused there): of the build
    # being written, a handle it made before
    def check_dragged(r : Reader, generation : UInt32, index : UInt32) : Nil
      unless generation == @attempt.to_u32 &+ 1
        r.refuse("a drag of a widget of build #{generation}, in build #{@attempt + 1}: it carries a handle of the build being written")
      end
      r.refuse("a drag of handle #{index}: the build made #{@checked.size} handles before it") unless index < @checked.size
    end

    # The widget of the build's handle `index` (a widget drag read: checked)
    def dragged(index : UInt32) : Widget
      @building.not_nil![index].not_nil!
    end

    # A widget drag crossing to the foreign side (an on_drop's payload): its widget's place in the live table, under
    # the live generation (added once, as `find` adds; a widget that no longer lives gets a place, through which
    # nothing is valid)
    def drag_handle(w : Widget) : {UInt32, UInt32}
      {@generation.to_u32, (@handles ||= HandleTable.new).add(w)}
    end

    # The handles of the live generation (the specs read how many)
    def live_handles : Int32
      @handles.try(&.size) || 0
    end

    private def foreign_side : Foreign
      @foreign
    end

    # The build a replay is making (its slots fire only once it is live), or the cell it makes
    def replay_generation : Int32 | CellOrigin
      @cell || @attempt
    end

    # An action of build `gen`, or of a cell made under it, fired: an older build's is refused, and a cell's that left
    # its matrix (the foreign side freed its actions); a live one's goes to the foreign side
    def fire_slot(gen, slot : UInt32, *payload) : Nil
      live = gen.is_a?(CellOrigin) ? gen.generation : gen
      raise Refusal.new("an action of build #{live} fired while build #{@generation} is live") unless live == @generation
      if gen.is_a?(CellOrigin)
        raise Refusal.new("an action of cell (#{gen.row}, #{gen.col}) fired after the cell left its matrix") if gen.left?
        request_rebuild if app_event(CELL, encode_payload(@payload, payload, gen, slot))
      else
        request_rebuild if app_event(slot, encode_payload(@payload, payload))
      end
    end

    # The adapter of a matrix this build places: the one of the build before by the matrix's key, else a new one;
    # re-pointed at the build's lens, which asks its structure
    private def grid_adapter(grid : GridLens, id : String?) : Widgets::VirtualMatrix::MatrixAdapter
      raise Refusal.new("a matrix inside a matrix's cell is not offered") if @in_cell
      key = {id, @placed.count { |k| k[0] == id } + 1}
      @placed << key
      a = @grids[key] ||= GridAdapter.new(self)
      a.place(grid.lens)
      a
    end

    # The cell of `grid` at `row`, `col`: the foreign side's answer - the id it keeps the cell's actions under, then
    # ONE element - checked whole, then replayed into the real builder (into a slot that adopts nothing); its actions
    # are the cell's, of the live build, and the adapter keeps the cell until it leaves
    def make_cell(grid : GridAdapter, row : Int32, col : Int32) : Widget
      bytes = @foreign.grid(grid.lens, row, col)
      r = @cell_reader.reset(bytes)
      id = CellOrigin.read_head(r)
      @in_cell = true # a statement in a cell is refused as such before the composites it is inside are asked
      r.refuse("cell (#{row}, #{col}) wrote no element: a cell is one") if r.done?
      check_element(r.u16.to_i32, r, 0)
      r.refuse("cell (#{row}, #{col}) wrote more than one element: a cell is one (an hstack holds several)") unless r.done?
      unless (id == 0) == (r.slots == 0)
        r.refuse("cell (#{row}, #{col}) wrote #{r.slots} actions under id #{id}: a cell with actions names them by an id above 0, one without by 0")
      end
      @cell = origin = id == 0 ? nil : CellOrigin.new(@generation, row, col, id)
      CellOrigin.read_head(r.reset(bytes))
      cell = nil
      with_container(@cell_slot) { cell = replay_element(r.u16.to_i32, r) }
      cell = cell.not_nil!
      grid.shown(origin, cell) if origin
      cell
    ensure
      @cell = nil
      @in_cell = false
    end

    # Cells with actions that left their matrix: their ids, in one event, for the foreign side to free their actions
    def cells_left(ids : Array(UInt32)) : Nil
      @payload.clear
      @payload.u32(ids.size.to_u32)
      ids.each { |id| @payload.u32(id) }
      @foreign.event(CELLS_LEFT, @payload.to_slice)
    end

    # A command's block fired (Host::Commands#after): it belongs to no build, so no generation is checked
    def fire_command(slot : UInt32, payload : Bytes) : Nil
      request_rebuild if app_event(slot, payload)
    end

    # An event that runs the app's code (an action, a command block, a hook, a bound write): the spans its matrices
    # answer may change there, so their memos are dropped (matrix.cr, Spans) - kept only when the foreign side answers
    # that none of the app's code ran (nil: a worker's mailbox tick that found nothing queued). Whether it asks for a
    # rebuild
    private def app_event(slot : UInt32, payload : Bytes) : Bool
      ran = true
      rebuild = @foreign.event(slot, payload)
      ran = !rebuild.nil?
      rebuild == true
    ensure
      @grids.each_value(&.drop_spans) if ran
    end

    # A matrix's span answer its adapter refused: the app is poisoned, as by a refused answer (HostApp)
    def span_refused(ex : Exception) : Nil
      refused(ex)
    end
  end

  # The calls of the dump's query, command and method lines (the boundary's `call`): arguments decoded, the def
  # called, its answer encoded. Commands act on `app`; without one they are refused.
  class Calls
    include Queries
    include Commands
    include CallReplay
    include Slots

    @out = Writer.new
    @payload = Writer.new
    # the arguments' reader, one for every call (both passes; replay_call decodes every argument before the def runs)
    @args = Reader.new(Bytes.empty)
    # the calls answered (a foreign side's crossings back into crymbleui)
    getter count = 0_i64
    # whether a call runs
    @calling = false

    def initialize(@app : GenApp? = nil)
    end

    # The answer of op `op` to `args` (valid until the next call), or a Refusal. ONE CALL AT A TIME: the arguments'
    # reader and the answer's writer serve every call, so a call made while one runs (a def that went back into the
    # foreign side, which called again) would reset the outer call's arguments and prepend its answer to the outer's.
    # No def does that today; one that did is refused here, not answered wrong.
    def call(op : Int32 | UInt32, args : Bytes) : Bytes
      raise Refusal.new("call op #{op}: called while another call runs (a def that calls back into the foreign side)") if @calling
      @calling = true
      begin
        @count += 1
        r = @args.reset(args)
        @out.clear
        if op.is_a?(UInt32) && op >= HandleCalls::FIND
          handle_call(op, r, args)
        else
          check_call(op.to_i32, r, 0)
          r.refuse("call op #{op}: #{r.remaining} bytes follow its arguments") unless r.done?
          replay_call(op.to_i32, r.reset(args), @out)
        end
        @out.to_slice
      ensure
        @calling = false
      end
    end

    # A handle call (handles.cr), its arguments checked whole before it acts: `find(id, class)` and `root()` answer a
    # handle or none; `set(generation, index, prop, value)` writes and answers whether it did, `get(generation, index,
    # prop)` answers the value or none - none, and nothing written, when the handle is not valid (handle_widget);
    # `find_all(generation, index, class)` answers the handles of the widget's widgets of the class, none through an
    # invalid one; `is(generation, index, class)` whether the handle is valid and its widget of the class
    private def handle_call(op : UInt32, r : Reader, args : Bytes) : Nil
      g = app("a handle").as?(GenApp) || raise Refusal.new("a handle call needs an app whose build is the foreign side's")
      case op
      when HandleCalls::FIND
        id = r.str
        c = r.u32
        r.refuse("find: #{r.remaining} bytes follow its arguments") unless r.done?
        r.refuse("find: no class #{c} (the vocabulary has #{Props::PARENT.size})") unless c < Props::PARENT.size
        g.find_handle(id, c.to_i32, @out)
      when HandleCalls::ROOT
        r.refuse("root: #{r.remaining} bytes follow its arguments") unless r.done?
        g.root_handle(@out)
      when HandleCalls::HOVERED
        r.refuse("hovered_widget: #{r.remaining} bytes follow its arguments") unless r.done?
        g.hovered_handle(@out)
      when HandleCalls::FIND_ALL
        gen, i, c = r.u32, r.u32, r.u32
        r.refuse("find_all: #{r.remaining} bytes follow its arguments") unless r.done?
        r.refuse("find_all: no class #{c} (the vocabulary has #{Props::PARENT.size})") unless c < Props::PARENT.size
        g.find_all_handles(gen, i, c.to_i32, @out)
      when HandleCalls::IS
        gen, i, c = r.u32, r.u32, r.u32
        r.refuse("is: #{r.remaining} bytes follow its arguments") unless r.done?
        r.refuse("is: no class #{c} (the vocabulary has #{Props::PARENT.size})") unless c < Props::PARENT.size
        @out.u8(g.handle_widget(gen, i, c.to_i32) ? 1_u8 : 0_u8)
      when HandleCalls::ANNOUNCE
        gen, i, k = HandleCalls.read_head(r)
        # the arguments checked whole before it acts: read once against the def, then again by the adapter
        rest = args[r.pos..]
        GridAdapter.check_announce(k, r)
        a = g.matrix_adapter(gen, i)
        @out.u8(a ? 1_u8 : 0_u8)
        a.try(&.announce(k, Reader.new(rest)))
      when HandleCalls::SET, HandleCalls::GET
        gen, i, p = HandleCalls.read_head(r)
        r.refuse("no property #{p} (the vocabulary has #{Props::COUNT})") unless p < Props::COUNT
        Props.check(p.to_i32, r) if op == HandleCalls::SET
        r.refuse("a handle call: #{r.remaining} bytes follow its arguments") unless r.done?
        w = g.handle_widget(gen, i, Props::CLASS[p])
        if op == HandleCalls::SET
          @out.u8(w ? 1_u8 : 0_u8)
          if w
            r.reset(args)
            3.times { r.u32 }
            Props.write(w, p.to_i32, r)
          end
        elsif w
          @out.u8(1_u8)
          Props.read(w, p.to_i32, @out)
        else
          @out.u8(0_u8)
        end
      else
        r.refuse("no handle call #{op}")
      end
    end

    private def app(command : String) : App
      @app || raise Refusal.new("#{command}: a command needs a running app (it acts on the app whose action or command block runs)")
    end

    # A timer a command answers (`every`'s): the app keeps it, its handle crosses
    private def answer_timer(t : Timer) : UInt32
      (@app || raise Refusal.new("a timer answered without an app")).answer(t)
    end

    # The receiver of `call`, a def of crymbleui's Timer: the timer the app answered under `handle` (taken out when the
    # def ends it: `CrymbleUIHost.ends_timer?`), or a Refusal
    private def answered_timer(call : String, handle : UInt32, ends : Bool) : Timer
      app = @app || raise Refusal.new("#{call}: a timer is a running app's (it acts on the app whose action or command block runs)")
      app.answered(handle, ends) || raise Refusal.new("#{call}: no timer #{handle} of this app (cancelled before, or another app's)")
    end

    private def answering(query : String) : Nil
      return if Host.in_callback?
      raise Refusal.new("#{query}: a query answers a callback while it runs (a custom widget's measure or paint); none runs")
    end

    def replay_generation : Int32
      0
    end

    def fire_slot(gen : Int32, slot : UInt32, *payload) : Nil
      (@app || raise Refusal.new("a command block fired without an app")).fire_command(slot, encode_payload(@payload, payload))
    end
  end
end
