require "./owners"
require "./wire"

# A MATRIX WHOSE DATA THE FOREIGN SIDE HOLDS: crymbleui's own VirtualMatrix over one GridAdapter, an ordinary
# MatrixAdapter whose answers come from the foreign side - its cells pulled one at a time when crymbleui makes them,
# each ONE element the foreign side writes with the builder and the host replays into crymbleui's real builder (a cell
# is an ordinary Text, TextInput, Button, ...). Every other def of crymbleui's adapter is derived by its form
# (`adapter_defs`, "The adapter" in docs/dump_format.md): a span (merged cells) asked a tile at a time and memoised,
# an answer or a write one crossing a call (a def the foreign grid's TYPE does not write asked no more until the next
# place; a question it hands on to another grid's default crymbleui's for that question), an announcement made through
# the matrix's handle; a cell outside the counts crymbleui's default without asking; the per-frame questions (`cell_read`, `start_frame`,
# highlights) keep crymbleui's default. Nothing crosses on a frame that makes no cell and asks no tile the memo lacks.
# The structure - counts, scroll order, line sizes - is asked each time a build places the matrix, after a write, and
# after an `invalidate_all!` announcement, kept, and compared: a change is announced (`invalidate_all!`, the adapter
# contract), an equal answer is not. A cell's
# actions are the ones it wrote when it was made: the foreign side keeps them under the id the cell's answer carries,
# until the host tells it the cell left.
module CrymbleUIHost
  # A matrix's data as a build names it: the slot of its lens in that build (the foreign side's own table)
  record GridLens, lens : UInt32

  # Where a cell's actions belong: the build its cell was made under, its place, the id the foreign side keeps the
  # actions under (the cell's answer names it), and the cell's widget. Once the cell left, its actions fire no more:
  # the foreign side has freed the id
  class CellOrigin
    getter generation, row, col, id
    getter? left = false
    property! widget : Widget

    def initialize(@generation : Int32, @row : Int32, @col : Int32, @id : UInt32)
    end

    # The cell left: its id, freed
    def leave : UInt32
      @left = true
      @id
    end

    # The head of a cell's answer (host/docs/dump_format.md, "Matrices"; a line of wire.samples): the id the foreign
    # side keeps the cell's actions under
    def self.read_head(r : Reader) : UInt32
      r.u32
    end

    # The head of the payload of its action at `slot` (host/docs/dump_format.md, "Matrices"; a line of wire.samples)
    def write_head(w : Writer, slot : UInt32) : Nil
      w.u32(id)
      w.u32(slot)
    end
  end

  # A MATRIX'S SPANS (merged cells), one span def's (a `grid span` line, GridAdapter.adapter_defs): the foreign side's answers, asked a TILE of
  # 16 x 16 cells at a time - crymbleui asks a span 4-6 times a frame for each cell in view, so one crossing a call is
  # out - and kept until a span may have changed: dropped (a new epoch) when a build places the matrix and after every
  # event that runs the app's code (`drop`). The last tile answers first (two compares), then a Hash by tile; at most
  # MOST tiles are kept (each 4 KB), past them every tile is dropped. A tile's cells are clipped to the counts, so
  # the foreign side is never asked a cell crymbleui never asks. Each answer is checked whole before any of it is
  # used: every box holds its cell and lies within the counts. Spans that overlap are answered as given, as crymbleui
  # takes a Crystal adapter's (it draws both): a check could see only the tiles kept, so whether it refused would
  # depend on what was in view before. A foreign grid whose TYPE does not write the def says so (u8 0): crymbleui's
  # default from then on, until the next place; a cell it hands on to another grid's default is crymbleui's for that
  # tile only
  class Spans
    SHIFT = 4
    SIDE  = 1 << SHIFT
    MOST  = 256

    # One tile: its place among the tiles, the epoch it was filled in, each cell's box row by row - r0, c0, r1, c1;
    # r0 -1: the default's (the cell alone)
    class Tile
      getter row : Int32
      getter col : Int32
      property epoch = 0
      getter boxes = Slice(Int32).new(1024)

      def initialize(@row : Int32, @col : Int32)
      end

      # The box of cell `i`, `j` of the tile (`row`, `col` its first cell): the cell alone where the default answered
      def box(i : Int32, j : Int32, row : Int32, col : Int32) : {Int32, Int32, Int32, Int32}
        x = ((i << SHIFT) | j) << 2
        r0 = @boxes[x]
        r0 < 0 ? {row + i, col + j, row + i, col + j} : {r0, @boxes[x + 1], @boxes[x + 2], @boxes[x + 3]}
      end
    end

    @tiles = {} of {Int32, Int32} => Tile
    @last : Tile? = nil
    @epoch = 1
    # whether the foreign side answers spans: until a tile says its grid's type does not write the def, then until the
    # next place
    getter? answered = true

    def initialize(@grid : GridAdapter, @k : UInt32)
    end

    # A build placed the matrix: every tile dropped, and the foreign side asked again (it may answer another grid)
    def placed : Nil
      @epoch += 1
      @answered = true
    end

    # The app's code ran: every tile dropped
    def drop : Nil
      @epoch += 1
    end

    # The span of cell `row`, `col` as the foreign side answers it; nil: crymbleui's default
    def at(row : Int32, col : Int32) : {Int32, Int32, Int32, Int32}?
      tr, tc = row >> SHIFT, col >> SHIFT
      t = @last
      unless t && t.epoch == @epoch && t.row == tr && t.col == tc
        return nil unless @answered
        t = tile(tr, tc) || return nil
        @last = t
      end
      x = (((row & (SIDE - 1)) << SHIFT) | (col & (SIDE - 1))) << 2
      b = t.boxes
      r0 = b[x]
      r0 < 0 ? nil : {r0, b[x + 1], b[x + 2], b[x + 3]}
    end

    # The tile at `tr`, `tc` of this epoch, asked when it has none; nil when the foreign side answers no span
    private def tile(tr : Int32, tc : Int32) : Tile?
      t = @tiles[{tr, tc}]?
      return t if t && t.epoch == @epoch
      unless t
        if @tiles.size >= MOST
          @tiles.reject! { |_, x| x.epoch != @epoch }
          @tiles.clear if @tiles.size >= MOST
        end
        t = Tile.new(tr, tc)
      end
      return nil unless fill(t)
      t.epoch = @epoch
      @tiles[{tr, tc}] = t
    end

    # A span answer (host/docs/dump_format.md, "Merged cells"; a line of wire.samples) of the `nr` x `nc` cells from
    # `row`, `col` of a matrix of `rows` x `cols` cells, into `boxes` (a tile's), each box checked to hold its cell and
    # lie within the counts: false when it answers none
    def self.read(r : Reader, boxes : Slice(Int32), row : Int32, col : Int32, nr : Int32, nc : Int32,
                  rows : Int32, cols : Int32) : Bool
      tag = r.u8
      if tag == 0
        r.refuse("the span answer of none ends after its tag: #{r.remaining} bytes follow") unless r.done?
        return false
      end
      r.refuse("the span answer's tag is #{tag}: 0 (none answered) or 1") unless tag == 1
      want = nr * nc * 16
      r.refuse("the span answer of #{nr} x #{nc} cells from (#{row}, #{col}) holds #{r.remaining} bytes, not #{want}") if r.remaining < want
      nr.times do |i|
        nc.times do |j|
          r0, c0, r1, c1 = r.i32, r.i32, r.i32, r.i32
          cr, cc = row + i, col + j
          if r0 == -1
            unless c0 == 0 && r1 == 0 && c1 == 0
              r.refuse("cell (#{cr}, #{cc}) answered #{r0} #{c0} #{r1} #{c1}: a cell its default answers is -1 0 0 0")
            end
          else
            unless r0 <= cr <= r1 && c0 <= cc <= c1
              r.refuse("cell (#{cr}, #{cc}) answered the span (#{r0}, #{c0})-(#{r1}, #{c1}), which does not hold it")
            end
            unless r0 >= 0 && c0 >= 0 && r1 < rows && c1 < cols
              r.refuse("cell (#{cr}, #{cc}) answered the span (#{r0}, #{c0})-(#{r1}, #{c1}), past the matrix's #{rows} x #{cols} cells")
            end
          end
          x = ((i << SHIFT) | j) << 2
          boxes[x], boxes[x + 1], boxes[x + 2], boxes[x + 3] = r0, c0, r1, c1
        end
      end
      r.refuse("the span answer of #{nr} x #{nc} cells from (#{row}, #{col}) ends after its cells: #{r.remaining} bytes follow") unless r.done?
      true
    end

    # The foreign side's answer for tile `t`, checked whole into it: false when its grid's type does not write the def
    private def fill(t : Tile) : Bool
      rows, cols = @grid.rows, @grid.cols
      row, col = t.row << SHIFT, t.col << SHIFT
      nr, nc = {SIDE, rows - row}.min, {SIDE, cols - col}.min
      r = @grid.ask_spans(@k, row, col, nr, nc)
      unless Spans.read(r, t.boxes, row, col, nr, nc, rows, cols)
        @answered = false
        @grid.spans_answered
        return false
      end
      true
    end
  end

  # THE VALUES OF A MATRIX'S ANSWERS (host/docs/dump_format.md, "The adapter"): each type of crymbleui's adapter defs
  # as the dump names it (`kind`), read from an answer and written into a question, by its type alone - Int32 `i32`,
  # Float64 `f64`, Bool `bool`, String `str`, Array `arr:`, a Tuple's or a NamedTuple's members in order `(..,..)`, a
  # nilable `opt:` (a tag)
  module GridValue
    def self.kind(t : T.class) : String forall T
      {% if T == Nil %}
        "nil"
      {% elsif T == Int32 %}
        "i32"
      {% elsif T == UInt8 %}
        "u8"
      {% elsif T == Float64 %}
        "f64"
      {% elsif T == Bool %}
        "bool"
      {% elsif T == String %}
        "str"
      {% elsif T.nilable? && T.union_types.size == 2 %}
        "opt:" + kind({{T.union_types.reject { |x| x == Nil }.first}})
      {% elsif T < Array %}
        "arr:" + kind({{T.type_vars[0]}})
      {% elsif T < Tuple %}
        "(" + [{% for x in T.type_vars %} kind({{x}}), {% end %}].join(",") + ")"
      {% elsif T < NamedTuple %}
        "(" + [{% for k in T.keys %} kind({{T[k]}}), {% end %}].join(",") + ")"
      {% else %}
        {% raise "a matrix adapter def's type #{T} has no kind (GridValue)" %}
      {% end %}
    end

    def self.read(r : Reader, t : T.class) : T forall T
      {% if T == Nil %}
        nil
      {% elsif T == Int32 %}
        r.i32
      {% elsif T == UInt8 %}
        r.u8
      {% elsif T == Float64 %}
        r.f64
      {% elsif T == Bool %}
        r.bool
      {% elsif T == String %}
        r.str
      {% elsif T.nilable? && T.union_types.size == 2 %}
        r.present? ? read(r, {{T.union_types.reject { |x| x == Nil }.first}}) : nil
      {% elsif T < Array %}
        Array({{T.type_vars[0]}}).new(r.count) { read(r, {{T.type_vars[0]}}) }
      {% elsif T < Tuple %}
        { {% for x, i in T.type_vars %}{% if i > 0 %},{% end %} read(r, {{x}}){% end %} }
      {% elsif T < NamedTuple %}
        { {% for k, i in T.keys %}{% if i > 0 %},{% end %} {{k}}: read(r, {{T[k]}}){% end %} }
      {% else %}
        {% raise "a matrix adapter def's answer of #{T} is not read (GridValue)" %}
      {% end %}
    end

    def self.write(w : Writer, v : Int32) : Nil
      w.i32(v)
    end

    def self.write(w : Writer, v : String) : Nil
      w.str(v)
    end
  end

  # The container a cell's element is replayed into: it adopts nothing (the builder's widget is the cell, and reaches
  # the matrix without a parent, as a Crystal adapter's `Text.new` does)
  class CellSlot < Widget
    include LeafLayout

    def add_child(child : Widget)
    end

    def perform_measure(constraints : BoxConstraints) : Size
      Size.new(0.0, 0.0)
    end
  end

  # ONE MATRIX's adapter, kept across builds (a build re-points its lens): its structure as last answered, its cells
  # made by the app that places it, and those with actions handed out since the build, until they leave; its spans;
  # the defs its foreign side left to their default
  class GridAdapter
    include Widgets::VirtualMatrix::MatrixAdapter

    # the cells handed out that the next look for cells that left waits for (twice those still shown after a look)
    PRUNE_FLOOR = 64

    getter lens = 0_u32
    # the counts as last answered
    @rows = 0
    @cols = 0
    # the scroll order and the line sizes when the foreign side answers them; nil: crymbleui's defaults
    @order : {Array(Int32), Array(Int32)}? = nil
    @sizes : {Array(Float64), Array(Float64)}? = nil
    @r = Reader.new(Bytes.empty)
    # the cells with actions handed to the matrix since the build placed it and not yet seen to leave; the ids of
    # those a look found gone
    @shown = [] of CellOrigin
    @prune_at = PRUNE_FLOOR
    @left = [] of UInt32
    # the memo of each span def (SPAN_DEFS)
    @spans = [] of Spans
    # the span defs that may be answered, one bit each (a tile of none clears its def's until the next place): a grid
    # without spans pays one read of it a call of crymbleui's, before crymbleui's default, whichever def is asked
    @spanning = 0_u32
    # the answer defs (ANSWER_DEFS) the foreign side left to their default since the last place, one bit each; whether an
    # announcement said the structure changed; the question's bytes
    @unanswered = 0_u64
    @stale = false
    @question = Writer.new
    # the next build after the one that left the matrix out came: nothing crosses any more (`unbind`)
    @unbound = false

    getter rows, cols

    def initialize(@app : GenApp)
      SPAN_DEFS.size.times { |k| @spans << Spans.new(self, k.to_u32) }
      @spanning = (1_u32 << SPAN_DEFS.size) &- 1
    end

    # THE ADAPTER'S DEFS (host/docs/dump_format.md, "The adapter"), read from crymbleui's HeaderlessMatrixAdapter and
    # the MatrixAdapter it includes (the first def of a name wins, in that order), each by its shape:
    # - private, `_`-prefixed (crymbleui's own), or a property (`x` with `x=`: the matrix's state): not offered;
    # - ending in `!`: an ANNOUNCEMENT, which the app makes on a matrix's handle (`announce`);
    # - answering a widget: the CELL (`cell_paint`, the `grid` callback);
    # - without arguments, a predicate (`?`) or without a value: an ANSWER, asked whenever crymbleui asks it
    #   (`has_active_highlights?`, `start_frame`: every frame; how often no signature says, and asking a structure def
    #   per call is never wrong, where keeping a per-frame def per build would be);
    # - without arguments otherwise: the STRUCTURE (asked each time a build places the matrix; read by its defs, each
    #   part by its reader `read_<def>` below);
    # - (row, col) whose default answers the cell alone, `{ {row, col}, {row, col} }`, or calls such a def with its
    #   arguments: a SPAN def (merged cells, asked a tile at a time: Spans), its number its place among SPAN_DEFS;
    # - whose default answers two of its arguments, `{row, col}` (where the cursor goes: `cell_assign`, `cell_move`): a
    #   WRITE - an ANSWER, then the structure asked again and every span anew;
    # - every other: an ANSWER, one crossing a call; its number its place among ANSWER_DEFS.
    # Every offered def is a line of the dump (`grid_lines`); a def the foreign grid's type does not write is crymbleui's
    # default from then on, until the next place; a question about a cell outside the counts (an argument named `*row`
    # or `*col` past them) is crymbleui's default, never asked. A def the host cannot derive from - an argument without
    # a type, arguments without a return type, a type with no kind on the wire (a Hash), a structure def without a
    # reader - fails the host's build, naming the def and what it lacks
    macro adapter_defs(headless, adapter, strict = true)
      {% faults = [] of ::NoReturn %}
      {% seen = {} of String => Bool %}
      {% all = [] of ::NoReturn %}
      {% for m in headless.resolve.methods + adapter.resolve.methods %}
        {% unless seen[m.name.stringify] %}
          {% seen[m.name.stringify] = true %}
          {% all << m %}
        {% end %}
      {% end %}
      {% lines = [] of ::NoReturn %}
      {% structures = [] of ::NoReturn %}
      {% spans = [] of ::NoReturn %}
      {% answers = [] of ::NoReturn %}
      {% announces = [] of ::NoReturn %}
      {% writes = [] of ::NoReturn %}
      {% for m in all %}
        {% n = m.name.stringify %}
        {% names = m.args.map(&.name.stringify) %}
        {% b = m.body %}
        {% if m.visibility != :public %}
        {% elsif n.starts_with?("_") %}
          {% lines << {"skip", n, "crymbleui's own (`_`)"} %}
        {% elsif n.ends_with?("=") || seen[n + "="] %}
          {% lines << {"skip", n, "a property: the matrix's state"} unless n.ends_with?("=") %}
        {% elsif (untyped = m.args.find(&.restriction.is_a?(Nop))) %}
          {% faults << "crymbleui's matrix adapter def `#{n.id}`: its argument `#{untyped.name}` has no type (the host " +
                       "derives its kind on the wire from it)" %}
        {% elsif m.return_type.is_a?(Nop) && !names.empty? && !n.ends_with?("!") %}
          {% faults << "crymbleui's matrix adapter def `#{n.id}`: it has arguments and no return type (the host derives " +
                       "its answer's kind from it)" %}
        {% elsif n.ends_with?("!") %}
          {% lines << {"announce", m} %}
          {% announces << m %}
        {% elsif !m.return_type.is_a?(Nop) && m.return_type.resolve <= ::CrymbleUI::Widget %}
          {% lines << {"cell", m} %}
        {% elsif names.empty? && (n.ends_with?("?") || m.return_type.is_a?(Nop) || m.return_type.resolve == ::Nil) %}
          {% lines << {"answer", m} %}
          {% answers << m %}
        {% elsif names.empty? %}
          {% unless @type.has_method?("read_" + n) %}
            {% faults << "crymbleui's matrix adapter def `#{n.id}` is a structure def (no arguments, a value), and the " +
                         "host has no reader for it: write `read_#{n.id}` in matrix.cr (its part of the structure " +
                         "answer, host/docs/dump_format.md \"Matrices\")" %}
          {% end %}
          {% lines << {"structure", m} %}
          {% structures << m %}
        {% elsif names.size == 2 &&
                   ((b.is_a?(TupleLiteral) && b.size == 2 &&
                     b.all? { |e| e.is_a?(TupleLiteral) && e.size == 2 && e[0].stringify == names[0] && e[1].stringify == names[1] }) ||
                   (b.is_a?(Call) && b.receiver.is_a?(Nop) && spans.map(&.name.stringify).includes?(b.name.stringify) &&
                     b.args.map(&.stringify) == names)) %}
          {% lines << {"span", m} %}
          {% spans << m %}
        {% elsif b.is_a?(TupleLiteral) && b.size == 2 && b.all? { |e| names.includes?(e.stringify) } %}
          {% lines << {"write", m} %}
          {% answers << m %}
          {% writes << n %}
        {% else %}
          {% lines << {"answer", m} %}
          {% answers << m %}
        {% end %}
      {% end %}
      # every type an offered def carries has a kind on the wire (GridValue's), else the build fails naming the def
      {% for l in lines %}
        {% if l[0] != "skip" && l[0] != "cell" %}
          {% m = l[1] %}
          {% level = m.args.map(&.restriction.resolve) %}
          {% level << m.return_type.resolve unless m.return_type.is_a?(Nop) %}
          {% for depth in [1, 2, 3, 4, 5] %}
            {% deeper = [] of ::NoReturn %}
            {% for t in level %}
              {% if [::Nil, ::Int32, ::UInt8, ::Float64, ::Bool, ::String].includes?(t) %}
              {% elsif t.nilable? && t.union_types.size == 2 %}
                {% deeper << t.union_types.reject { |x| x == ::Nil }.first %}
              {% elsif t < ::Array || t < ::Tuple %}
                {% t.type_vars.each { |x| deeper << x } %}
              {% elsif t < ::NamedTuple %}
                {% t.keys.each { |k| deeper << t[k] } %}
              {% else %}
                {% faults << "crymbleui's matrix adapter def `#{m.name}`: its type #{t} has no kind on the wire " +
                             "(GridValue: Int32, UInt8, Float64, Bool, String, an Array, Tuple or NamedTuple of them, a " +
                             "nilable one)" %}
              {% end %}
            {% end %}
            {% level = deeper %}
          {% end %}
        {% end %}
      {% end %}
      # what the defs lack (`strict`: the host's build fails, naming the first; a spec's adapter reads them instead)
      {% raise faults[0] if strict && !faults.empty? %}
      DEF_FAULTS = [{{faults.splat}}] of String
      {% if faults.empty? %}
      SPAN_DEFS = [{{spans.map(&.name.stringify).splat}}] of String
      STRUCTURE_DEFS = [{{structures.map(&.name.stringify).splat}}] of String
      ANSWER_DEFS = [{{answers.map(&.name.stringify).splat}}] of String
      ANNOUNCE_DEFS = [{{announces.map(&.name.stringify).splat}}] of String

      # The structure answer, read by its parts in the dump's order (each structure def's reader), checked whole:
      # whether it differs from the last
      private def read_structure(bytes : Bytes) : Bool
        r = @r.reset(bytes)
        changed = false
        {% for m in structures %}
          changed = read_{{m.name}}(r) || changed
        {% end %}
        r.refuse("the structure answer ends after its #{STRUCTURE_DEFS.last.lchop("get_")}: #{r.remaining} bytes follow") unless r.done?
        changed
      end

      # The adapter's lines of the dump, in the defs' order: `grid <form> <name> <answer kind> <argument>:<kind>..`
      # and `skip grid <name> <why>`; then crymbleui's constants of the adapter with a kind: `const <owner> <name>
      # <kind> <value>`
      def self.grid_lines(io : IO) : Nil
        {% for l in lines %}
          {% if l[0] == "skip" %}
            io << {{"skip grid " + l[1] + " " + l[2] + "\n"}}
          {% else %}
            {% m = l[1] %}
            io << {{"grid " + l[0] + " " + m.name.stringify + " "}}
            {% if l[0] == "cell" %}
              io << "el"
            {% elsif m.return_type.is_a?(Nop) %}
              io << "nil"
            {% else %}
              io << GridValue.kind({{m.return_type.resolve}})
            {% end %}
            {% if l[0] == "structure" %}
              io << {{m.abstract? ? " req" : " opt"}}
            {% end %}
            {% for a in m.args %}
              io << {{" " + a.name.stringify + ":"}} << GridValue.kind({{a.restriction.resolve}})
            {% end %}
            io << '\n'
          {% end %}
        {% end %}
        {% for c in adapter.resolve.constants %}
          {% v = adapter.resolve.constant(c) %}
          {% if v.is_a?(NumberLiteral) && v.kind == :f64 %}
            io << {{"const " + adapter.resolve.name(generic_args: false).split("::").last + " " + c.stringify + " f64 "}} << {{v}} << '\n'
          {% end %}
        {% end %}
      end

      {% for m, k in spans %}
        @[AlwaysInline]
        def {{m.name}}({{m.args.splat}}) : {{m.return_type}}
          return super if @spanning.bit({{k}}) == 0 || !held?({{m.args[0].name}}, {{m.args[1].name}})
          if b = span({{k}}, {{m.args[0].name}}, {{m.args[1].name}})
            { {b[0], b[1]}, {b[2], b[3]} }
          else
            super
          end
        end
      {% end %}

      {% for m, k in answers %}
        def {{m.name}}({{m.args.splat}}) : {{m.return_type}}
          return super if @unanswered.bit({{k}}) == 1
          {% for a in m.args %}
            {% if a.name.stringify.ends_with?("row") %}
              return super unless 0 <= {{a.name}} < @rows
            {% elsif a.name.stringify.ends_with?("col") %}
              return super unless 0 <= {{a.name}} < @cols
            {% end %}
          {% end %}
          w = @question
          w.clear
          {% for a in m.args %}
            GridValue.write(w, {{a.name}})
          {% end %}
          r = ask({{k}}, w.to_slice) || return super
          v = GridValue.read(r, {{m.return_type.resolve}})
          r.refuse("the answer of #{ANSWER_DEFS[{{k}}]} ends after its value: #{r.remaining} bytes follow") unless r.done?
          {% if writes.includes?(m.name.stringify) %}
            wrote
          {% end %}
          v
        rescue ex : Refusal
          @app.span_refused(ex)
          raise ex
        end
      {% end %}

      # The announcement `k` of ANNOUNCE_DEFS with its arguments (`r`, read whole first) made on this adapter's matrix
      # (a handle call): an announcement says the grid changed, so every span is asked anew - and, for one without
      # arguments (`invalidate_all!`: the structure changed), the structure too, when crymbleui next reads it
      def self.check_announce(k : UInt32, r : Reader) : Nil
        case k
        {% for m, k in announces %}
        when {{k}}
          {% for a in m.args %}
            GridValue.read(r, {{a.restriction.resolve}})
          {% end %}
          r.refuse("announcement {{m.name}}: #{r.remaining} bytes follow its arguments") unless r.done?
        {% end %}
        else
          r.refuse("no announcement #{k} (the adapter has #{ANNOUNCE_DEFS.size})")
        end
      end

      # (`r` holds the arguments `check_announce` read whole: `Calls` checks them before it finds the matrix)
      def announce(k : UInt32, r : Reader) : Nil
        case k
        {% for m, k in announces %}
        when {{k}}
          {% for a in m.args %}
            {{a.name}} = GridValue.read(r, {{a.restriction.resolve}})
          {% end %}
          drop_spans
          {% if m.args.empty? %}
            @stale = true
          {% end %}
          {{m.name}}({{m.args.map(&.name).splat}})
        {% end %}
        else
          r.refuse("no announcement #{k} (the adapter has #{ANNOUNCE_DEFS.size})")
        end
      end
      {% end %}
    end

    # THE STRUCTURE ANSWER (host/docs/dump_format.md, "Matrices") is read part by part: a reader a structure def (a
    # `grid structure` line), named `read_` and the def's name, reads its part checked, keeps it, and says whether it
    # differs from the last. `adapter_defs` reads the answer by the dump's structure lines (`read_structure`), and fails
    # the host's build, naming it, on a structure def without a reader here. A refused answer poisons the app: what a
    # reader kept before the refusal is never used
    private def read_row_count(r : Reader) : Bool
      rows = r.i32
      (rows != @rows).tap { @rows = rows }
    end

    # (both counts checked here: the rows are read first)
    private def read_col_count(r : Reader) : Bool
      cols = r.i32
      r.refuse("a matrix of #{@rows} x #{cols}: counts are not negative") if @rows < 0 || cols < 0
      (cols != @cols).tap { @cols = cols }
    end

    private def read_get_scrollorder(r : Reader) : Bool
      order = r.present? ? {lines(r, @rows, "row"), lines(r, @cols, "column")} : nil
      (order != @order).tap { @order = order }
    end

    private def read_get_sizes(r : Reader) : Bool
      sizes = r.present? ? {sizes(r, @rows, "row"), sizes(r, @cols, "column")} : nil
      (sizes != @sizes).tap { @sizes = sizes }
    end

    adapter_defs(::CrymbleUI::Widgets::VirtualMatrix::HeaderlessMatrixAdapter, ::CrymbleUI::Widgets::VirtualMatrix::MatrixAdapter)

    # The foreign side's answer of def `k` of ANSWER_DEFS to the question in `args`: its value's reader; nil when a
    # default answered - its grid's type's (u8 0: the def is crymbleui's from then on, until the next place) or another
    # grid's it handed the question on to (u8 2: crymbleui's for this question)
    private def ask(k : Int32, args : Bytes) : Reader?
      r = @r.reset(@app.foreign.adapter(@lens, k.to_u32, args))
      tag = r.u8
      return r if tag == 1
      r.refuse("the answer's tag is #{tag}: 0 (its type's default), 1 (a value) or 2 (handed on)") unless tag == 0 || tag == 2
      r.refuse("the answer of a default ends after its tag: #{r.remaining} bytes follow") unless r.done?
      @unanswered |= 1_u64 << k if tag == 0
      nil
    end

    # Whether cell `row`, `col` lies within the counts: crymbleui may ask one outside them (the cursor of an empty
    # matrix at 0, 0), which its default answers without asking the foreign side
    private def held?(row : Int32, col : Int32) : Bool
      0 <= row < @rows && 0 <= col < @cols
    end

    # A write answered: every span is asked anew, and the structure, announced when it changed
    private def wrote : Nil
      drop_spans
      invalidate_all! if read_structure(@app.foreign.grid(@lens, -1, -1))
    end

    # The structure asked again when an announcement said it changed (`invalidate_all!`), as crymbleui reads it next
    private def fresh : Nil
      return unless @stale
      @stale = false
      read_structure(@app.foreign.grid(@lens, -1, -1))
    end

    # The span of def `k` at `row`, `col` as the foreign side answers it (nil: crymbleui's default); a refused answer
    # poisons the app, as a refused cell does
    private def span(k : Int32, row : Int32, col : Int32) : {Int32, Int32, Int32, Int32}?
      @spans[k].at(row, col)
    rescue ex : Refusal
      @app.span_refused(ex)
      raise ex
    end

    # The foreign side's span answer of def `k` for the `rows` x `cols` cells from `row`, `col`: its reader
    def ask_spans(k : UInt32, row : Int32, col : Int32, rows : Int32, cols : Int32) : Reader
      @r.reset(@app.foreign.spans(@lens, k, row, col, rows, cols))
    end

    # A span def's memo learned its def answers none: the defs that still may
    def spans_answered : Nil
      @spanning = 0_u32
      @spans.each_with_index { |s, k| @spanning |= 1_u32 << k if s.answered? }
    end

    # The app's code ran (an event): the spans it answers may have changed
    def drop_spans : Nil
      @spans.each(&.drop)
    end

    # A build placed the matrix with `lens`: its structure asked, and announced when it changed since the last build
    # (an adapter not yet bound to a matrix announces nothing: crymbleui reads it whole when the matrix is made). The
    # last build's cells go with it (the foreign side drops their actions at a build)
    def place(lens : UInt32) : Nil
      @lens = lens
      @shown.clear
      @prune_at = PRUNE_FLOOR
      @spans.each(&.placed)
      @spanning = (1_u32 << SPAN_DEFS.size) &- 1
      @unanswered = 0_u64
      @stale = false
      invalidate_all! if read_structure(@app.foreign.grid(lens, -1, -1))
    end

    # The build after the one that left this adapter's matrix out: the foreign side has dropped the lenses of the build
    # it was placed in, so nothing crosses any more - every def crymbleui's default, without asking, a cell an empty
    # one, the structure the last answered
    def unbind : Nil
      @unbound = true
      @unanswered = UInt64::MAX
      @spanning = 0_u32
      @stale = false
      @shown.clear
    end

    # A cell with actions handed to the matrix: its origin and its widget
    def shown(cell : CellOrigin, widget : Widget) : Nil
      cell.widget = widget
      @shown << cell
    end

    # Between the matrix's cell updates (crymbleui calls it once in a frame that does matrix work, never in an idle
    # one): once the cells handed out doubled since the last look, those that left - crymbleui let them go: no parent
    # (MATRIX_LAWS "Cells") - are told to the foreign side in one event, which frees their actions; then the foreign
    # side's own `start_frame` is asked (the answer `adapter_defs` wrote)
    def start_frame : Nil
      prune if @shown.size >= @prune_at
      previous_def
    end

    private def prune : Nil
      @left.clear
      @shown.reject! do |c|
        next false if c.widget.parent
        @left << c.leave
        true
      end
      @prune_at = {2 * @shown.size, PRUNE_FLOOR}.max
      @app.cells_left(@left) unless @left.empty?
    end

    # A scroll order of `n` lines: each line once. `n` is the foreign side's count: nothing is made from it before the
    # entries read (as many as the bytes left can hold) are `n`
    private def lines(r : Reader, n : Int32, what : String) : Array(Int32)
      at = r.pos
      a = Array(Int32).new(r.count(4)) { r.i32 }
      ok = a.size == n && begin
        seen = Slice(Bool).new(n, false)
        a.all? { |i| 0 <= i < n && !seen[i] && (seen[i] = true) }
      end
      r.refuse("the #{what} scroll order (at byte #{at}) is not each of the #{n} #{what}s once") unless ok
      a
    end

    # `n` line sizes, each a finite number not below 0
    private def sizes(r : Reader, n : Int32, what : String) : Array(Float64)
      at = r.pos
      a = Array(Float64).new(r.count(8)) { r.f64 }
      unless a.size == n && a.all? { |s| s.finite? && s >= 0 }
        r.refuse("the #{what} sizes (at byte #{at}) are not #{n} finite sizes of at least 0")
      end
      a
    end

    # the matrix owns (and changes) what it gets: a copy. Not answered: every line in its place - crymbleui's
    # HeaderlessMatrixAdapter order, made presized (its `(0...n).to_a` grows the array, ~1.8 M instructions more per
    # build of a 10,000-row matrix)
    def get_scrollorder : {Array(Int32), Array(Int32)}
      fresh
      if o = @order
        {o[0].dup, o[1].dup}
      else
        {Array.new(@rows) { |i| i }, Array.new(@cols) { |i| i }}
      end
    end

    def get_sizes : {Array(Float64), Array(Float64)}
      fresh
      if s = @sizes
        {s[0].dup, s[1].dup}
      else
        super
      end
    end

    def cell_paint(row : Int32, col : Int32) : Widget
      return CellSlot.new if @unbound
      @app.make_cell(self, row, col)
    end
  end
end
