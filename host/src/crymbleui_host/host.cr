require "./replay"
require "./session"

lib LibCrymbleUI
  # The foreign side's callbacks (host/docs/dump_format.md, "The boundary"), each a C function pointer taken as Void*
  # (a Proc-typed field would read two words). `measure` and `paint` answer custom widgets, `grid` matrices (null: the
  # foreign side places none).
  struct Callbacks
    user : Void*
    build : Void*   # (user, out : UInt8**, out_len : SizeT*) -> Int32: 0, the build's bytes
    event : Void*   # (user, slot : UInt32, payload : UInt8*, len : SizeT) -> Int32: 0 done, 1 rebuild
    measure : Void* # (user, kind, data, len, constraints : Float64[4], size : Float64[2]) -> Int32
    paint : Void*   # (user, kind, data, len, bounds : Float64[4], out, out_len) -> Int32
    grid : Void*    # (user, lens, row, col, out, out_len) -> Int32: a matrix's cell (row >= 0) or structure (-1)
    answer : Void*  # (user, slot, args, len, out, out_len) -> Int32: a function's answer (null: it places none)
    kinds : Void*   # (user) -> Int32: how many custom widget kinds its registry holds, -1 failed (null: it numbers none)
  end
end

module CrymbleUIHost
  # A foreign callback failed (a panic the foreign side kept), or the app failed before and calls nothing more
  class ForeignError < Exception
  end

  # ONE FOREIGN APP's side of the boundary: its callbacks as the Foreign a replay and its custom widgets ask, its first
  # failure, its counters. A failure - a callback that failed, a build the replay refused or crymbleui raised building - poisons the
  # app: from then on no callback of it is called (a raise at once), and in a window it quits. Its end (`finish`: it is
  # dropped, its start failed, its window closed) does the same for good: the foreign side frees what the callbacks
  # reach once the table function that ended the app returns, so whatever still holds this host (a timer its start
  # asked for, left in crymbleui's scheduler by a start that failed) calls nothing. Every callback runs inside
  # `callback`, so the table knows it is called from one (only `call` and `last_error` are allowed there) and whose
  # commands a `call` runs.
  class Host < Foreign
    # The slot of the app's start (`App#on_start`, once, before the first frame): the foreign side's `start` runs there
    START = 0xFFFF_FFFF_u32
    # The `answer` callback's reserved slot: the window's background (`App#app_background_color`, every frame)
    BACKGROUND = 0xFFFF_FFFF_u32
    # Its second: a matrix's spans, a tile at a time (host/docs/dump_format.md, "Merged cells")
    SPANS = 0xFFFF_FFFE_u32
    # Its third: a matrix adapter's answer (host/docs/dump_format.md, "The adapter")
    ADAPTER = 0xFFFF_FFFD_u32

    @@depth = 0
    @@current : Host? = nil

    # The host whose callback runs now (nil outside every callback)
    def self.current : Host?
      @@current
    end

    def self.in_callback? : Bool
      @@depth > 0
    end

    # The block runs as a callback of `host`: the table knows it is called from one (only `call` and `last_error` are
    # allowed there), and whose commands and queries a `call` answers
    def self.in_callback_of(host : Host?, & : -> T) : T forall T
      outer = @@current
      @@depth += 1
      @@current = host
      begin
        yield
      ensure
        @@depth -= 1
        @@current = outer
      end
    end

    getter failure : String? = nil
    getter? ended = false
    getter builds = 0_i64
    getter actions = 0_i64
    getter measures = 0_i64
    getter paints = 0_i64
    # matrix cells made (each one grid crossing), matrix structures asked (one a matrix a build places), and the
    # events that told cells left (each one crossing)
    getter cells = 0_i64
    getter structures = 0_i64
    getter cells_left = 0_i64
    # the functions' answers asked (each one crossing: as often as crymbleui calls a Crystal proc in its place)
    getter answers = 0_i64
    # the tiles of matrix spans asked (each one crossing)
    getter spans = 0_i64
    @span_args = Writer.new
    # the answers of matrix adapter defs asked (each one crossing)
    getter grid_answers = 0_i64
    # instructions in custom widgets' measures and paints, foreign side and host (the paint list's replay) alike,
    # when the counters are open
    getter measure_instructions = 0_i64
    getter paint_instructions = 0_i64
    property! app : HostApp
    getter calls : Calls { Calls.new(app) }
    @user : Void*
    @build : Proc(Void*, UInt8**, LibC::SizeT*, Int32)
    @event : Proc(Void*, UInt32, UInt8*, LibC::SizeT, Int32)
    @measure : Proc(Void*, UInt32, UInt8*, LibC::SizeT, Float64*, Float64*, Int32)?
    @paint : Proc(Void*, UInt32, UInt8*, LibC::SizeT, Float64*, UInt8**, LibC::SizeT*, Int32)?
    @grid : Proc(Void*, UInt32, Int32, Int32, UInt8**, LibC::SizeT*, Int32)?
    @answer : Proc(Void*, UInt32, UInt8*, LibC::SizeT, UInt8**, LibC::SizeT*, Int32)?
    @kinds : Proc(Void*, Int32)?

    def initialize(cb : LibCrymbleUI::Callbacks)
      raise Refusal.new("the callbacks have no build or event function") if cb.build.null? || cb.event.null?
      @user = cb.user
      @build = Proc(Void*, UInt8**, LibC::SizeT*, Int32).new(cb.build, Pointer(Void).null)
      @event = Proc(Void*, UInt32, UInt8*, LibC::SizeT, Int32).new(cb.event, Pointer(Void).null)
      @measure = Proc(Void*, UInt32, UInt8*, LibC::SizeT, Float64*, Float64*, Int32).new(cb.measure, Pointer(Void).null) unless cb.measure.null?
      @paint = Proc(Void*, UInt32, UInt8*, LibC::SizeT, Float64*, UInt8**, LibC::SizeT*, Int32).new(cb.paint, Pointer(Void).null) unless cb.paint.null?
      @grid = Proc(Void*, UInt32, Int32, Int32, UInt8**, LibC::SizeT*, Int32).new(cb.grid, Pointer(Void).null) unless cb.grid.null?
      @answer = Proc(Void*, UInt32, UInt8*, LibC::SizeT, UInt8**, LibC::SizeT*, Int32).new(cb.answer, Pointer(Void).null) unless cb.answer.null?
      @kinds = Proc(Void*, Int32).new(cb.kinds, Pointer(Void).null) unless cb.kinds.null?
    end

    # One encoded build: the bytes the foreign side keeps until its next build (replayed at once)
    def build_bytes : Bytes
      ptr = Pointer(UInt8).null
      len = LibC::SizeT.new(0)
      rc = callback("build") { @build.call(@user, pointerof(ptr), pointerof(len)) }
      fail!("the build callback answered #{rc}") unless rc == 0
      @builds += 1
      ptr.null? ? Bytes.empty : Bytes.new(ptr, len, read_only: true)
    end

    # The `event` callback: 0 done, 1 rebuild, 2 none of the app's code ran (nil: dump_format.md, "The C ABI")
    def event(slot : UInt32, payload : Bytes) : Bool?
      rc = callback("event") { @event.call(@user, slot, payload.to_unsafe, LibC::SizeT.new(payload.size)) }
      fail!("the event callback answered #{rc}") unless 0 <= rc <= 2
      if slot == GenApp::CELLS_LEFT
        @cells_left += 1
      elsif slot != START && slot != GenApp::HOOKS_LEFT
        @actions += 1
      end
      rc == 2 ? nil : rc == 1
    end

    # How many custom widget kinds the foreign side's registry holds: the `kinds` callback (asked only for a kind past
    # the count it answered last; null: it numbers none)
    def kinds : UInt32
      f = @kinds || return 0_u32
      callback("kinds") { f.call(@user) }.to_u32 # a failure (-1) poisons the app
    end

    # A custom widget's size: the foreign side's `measure` callback with the constraints as four f64 (min and max
    # width, min and max height: BoxConstraints' wire order), answering two (width, height)
    def measure(kind : UInt32, data : Bytes, constraints : BoxConstraints) : Size
      f = @measure || fail!("a custom widget was placed, and the callbacks have no measure function")
      c = StaticArray[constraints.min_width, constraints.max_width, constraints.min_height, constraints.max_height]
      size = StaticArray[0.0, 0.0]
      @measure_instructions += counted do
        rc = callback("measure") do
          @measures += 1
          f.call(@user, kind, data.to_unsafe, LibC::SizeT.new(data.size), c.to_unsafe, size.to_unsafe)
        end
        fail!("the measure callback answered #{rc}") unless rc == 0
      end
      Size.new(size[0], size[1])
    end

    # A custom widget's primitives: the foreign side's `paint` callback with the bounds as four f64 (x, y, width,
    # height), answering a paint list, which the block replays while it is valid (until the next paint). A paint list
    # the replay refuses poisons the app, as a refused build does
    def paint(kind : UInt32, data : Bytes, bounds : Rect, & : Bytes -> Array(DrawPrimitive)) : Array(DrawPrimitive)
      f = @paint || fail!("a custom widget was placed, and the callbacks have no paint function")
      b = StaticArray[bounds.x, bounds.y, bounds.width, bounds.height]
      drawn = nil
      @paint_instructions += counted do
        ptr = Pointer(UInt8).null
        len = LibC::SizeT.new(0)
        rc = callback("paint") do
          @paints += 1
          f.call(@user, kind, data.to_unsafe, LibC::SizeT.new(data.size), b.to_unsafe, pointerof(ptr), pointerof(len))
        end
        fail!("the paint callback answered #{rc}") unless rc == 0
        list = ptr.null? ? Bytes.empty : Bytes.new(ptr, len, read_only: true)
        begin
          drawn = yield list
        rescue ex
          poison(ex)
          raise ex
        end
      end
      drawn.not_nil!
    end

    # A matrix's structure (`row` -1) or its cell at `row`, `col`: the `grid` callback (host/docs/dump_format.md,
    # "Matrices"), each counted
    def grid(lens : UInt32, row : Int32, col : Int32) : Bytes
      row < 0 ? (@structures += 1) : (@cells += 1)
      f = @grid || fail!("a matrix was placed, and the callbacks have no grid function")
      ptr = Pointer(UInt8).null
      len = LibC::SizeT.new(0)
      rc = callback("grid") { f.call(@user, lens, row, col, pointerof(ptr), pointerof(len)) }
      fail!("the grid callback answered #{rc} for a #{row < 0 ? "structure" : "cell"}") unless rc == 0
      ptr.null? ? Bytes.empty : Bytes.new(ptr, len, read_only: true)
    end

    # A function's answer: the `answer` callback with its slot and its arguments (host/docs/dump_format.md, "The
    # boundary"), the answer's bytes valid until the next answer
    def answer(slot : UInt32, args : Bytes) : Bytes
      f = @answer || fail!("a function argument was placed, and the callbacks have no answer function")
      @answers += 1
      ask(f, slot, args)
    end

    # A tile of a matrix's spans: the `answer` callback at its reserved slot SPANS, its arguments the lens, the span def
    # and the tile's first row, first column, rows and columns; callbacks without an answer function answer none
    def spans(lens : UInt32, k : UInt32, row : Int32, col : Int32, rows : Int32, cols : Int32) : Bytes
      f = @answer || return Bytes[0]
      @spans += 1
      w = @span_args
      w.clear
      Host.span_question(w, lens, k, row, col, rows, cols)
      ask(f, SPANS, w.to_slice)
    end

    # The span question (host/docs/dump_format.md, "Merged cells"; a line of wire.samples): the lens, the span def, the
    # tile's first row and column, its rows and columns
    def self.span_question(w : Writer, lens : UInt32, k : UInt32, row : Int32, col : Int32, rows : Int32, cols : Int32) : Nil
      w.u32(lens)
      w.u32(k)
      {row, col, rows, cols}.each { |v| w.i32(v) }
    end

    # A matrix adapter def's answer: the `answer` callback at its reserved slot ADAPTER, its arguments the lens, the
    # def's number among the dump's `grid answer` and `grid write` lines, then the def's arguments (`args`); callbacks
    # without an answer function answer none, and so does a failed app, asked nothing: its end releases the tree, and
    # the commit of a matrix's open edit is then crymbleui's default (a failed app runs none of its code)
    def adapter(lens : UInt32, k : UInt32, args : Bytes) : Bytes
      return Bytes[0] if @failure
      f = @answer || return Bytes[0]
      @grid_answers += 1
      w = @span_args
      w.clear
      Host.adapter_question(w, lens, k, args)
      ask(f, ADAPTER, w.to_slice)
    end

    # The adapter question (host/docs/dump_format.md, "The adapter"; a line of wire.samples): the lens, the def, its
    # arguments
    def self.adapter_question(w : Writer, lens : UInt32, k : UInt32, args : Bytes) : Nil
      w.u32(lens)
      w.u32(k)
      w.io.write(args)
    end

    # The `answer` callback at its reserved slot (BACKGROUND); callbacks without an answer function answer none, and so
    # does an ended or a failed app, asked nothing: crymbleui's default background (GenApp asks no more then)
    def background : Bytes
      return Bytes.empty if @ended || @failure
      f = @answer || return Bytes.empty
      ask(f, BACKGROUND, Bytes.empty)
    end

    private def ask(f, slot : UInt32, args : Bytes) : Bytes
      ptr = Pointer(UInt8).null
      len = LibC::SizeT.new(0)
      rc = callback("answer") do
        f.call(@user, slot, args.to_unsafe, LibC::SizeT.new(args.size), pointerof(ptr), pointerof(len))
      end
      fail!("the answer callback answered #{rc}") unless rc == 0
      ptr.null? ? Bytes.empty : Bytes.new(ptr, len, read_only: true)
    end

    # The block's instructions, when the app's counters are open (0 otherwise)
    private def counted(& : -> _) : Int64
      unless c = @app.try(&.counters)
        yield
        return 0_i64
      end
      n = c.measure { yield }.exact_instructions
      n >= 0 ? n : 0_i64
    end

    # The app ended: no callback of it is called again
    def finish : Nil
      @ended = true
      @app.try(&.forget_bindings) # the Sources it kept: no build of it comes again
    end

    # Run one callback: none of an ended or a poisoned app, -1 poisons it
    private def callback(what : String, & : -> Int32) : Int32
      raise ForeignError.new("the app ended: none of its callbacks is called (the #{what} callback was asked)") if @ended
      if f = @failure
        raise ForeignError.new("the app failed before: #{f}")
      end
      rc = Host.in_callback_of(self) { yield }
      fail!("the #{what} callback failed: the foreign side keeps its panic") if rc < 0
      rc
    end

    # The app's first failure: it is poisoned, and a window quits (the loop would rescue the raise and show a dead
    # app); the raise goes on
    def poison(ex : Exception) : Nil
      return if @failure
      @failure = ex.message || ex.class.name
      @app.try(&.quit)
    end

    private def fail!(message : String) : NoReturn
      ex = ForeignError.new(message)
      poison(ex)
      raise ex
    end
  end

  # The app a host runs: GenApp, its failures recorded on the host, its command timers kept so its end cancels them
  class HostApp < GenApp
    getter host : Host
    # instructions spent in builds (the callback, the check, the replay), when the counters are open
    getter build_instructions = 0_i64
    property counters : CrymbleUI::Testing::PerfCounters? = nil
    @timers = {} of Int32 => CrymbleUI::Timer
    @timer_seq = 0

    def initialize(@host : Host)
      super(@host)
      @host.app = self
    end

    # Whether the app has failed (its host is poisoned): the quit of a failure is none the app asked for
    def failed? : Bool
      !@host.failure.nil?
    end

    # A function's answer or a hook the host refuses poisons the app, as a refused build does
    protected def refused(ex : Exception) : Nil
      @host.poison(ex)
    end

    # A cell the replay refuses (or crymbleui raises making) poisons the app, as a refused build does
    def make_cell(grid : GridAdapter, row : Int32, col : Int32) : CrymbleUI::Widget
      super
    rescue ex
      @host.poison(ex)
      raise ex
    end

    # A failed app builds nothing more: its rebuild returns at once instead of raising again, so the frame goes on and
    # lifts crymbleui's input barrier. A rebuild that raised every frame would hold the input queued behind it for good
    # (headless, an act that typed on after the rebuild a keystroke asked had failed spun forever). The window quits
    # (`Host#poison`); the input after the failure reaches the last tree, whose callbacks the host refuses
    def rebuild
      return if failed?
      super
    end

    def build : CrymbleUI::Widget
      root = nil
      if c = @counters
        s = c.measure { root = super }
        @build_instructions += s.exact_instructions
      else
        root = super
      end
      root.not_nil!
    rescue ex
      @host.poison(ex)
      raise ex
    end

    # The foreign side's start, where it can ask for its first timers (the renderer calls this once, before the first
    # frame, as for a Crystal app)
    def on_start
      fire_command(Host::START, Bytes.empty)
    end

    # App#after, the timer kept until it fires or the app ends
    def after(delay : Time::Span, &block : -> Nil) : CrymbleUI::Timer
      id = (@timer_seq += 1)
      t = super(delay) do
        @timers.delete(id)
        block.call
      end
      @timers[id] = t
      t
    end

    # The command timers still pending
    def pending_timers : Int32
      @timers.size
    end

    # Cancel every pending command timer and every timer the app answered (`every`'s): none of them fires after the
    # app ends
    def cancel_timers : Nil
      @timers.each_value(&.cancel)
      @timers.clear
      @answered.each_value(&.cancel)
      @answered.clear
    end
  end

  # THE HEADLESS APP of the testing API: a Session of a HostApp, its handle, its counters. At most one is live.
  class Headless
    @@live : Headless? = nil
    @@handles = 0

    getter handle : Int32
    getter host : Host
    getter session : Session
    getter counters : CrymbleUI::Testing::PerfCounters
    # a drop asked from inside a callback: the app ends when the act it ran in returns
    property? ending = false
    @start : CrymbleUI::Testing::PerfCounters::Sample
    @start_layouts : Int32

    def self.live : Headless?
      @@live
    end

    # The live app of `handle`, or a Refusal
    def self.of(handle : Int32) : Headless
      h = @@live
      raise Refusal.new("no headless app #{handle} (dropped, or never started)") unless h && h.handle == handle
      h
    end

    def self.start(cb : LibCrymbleUI::Callbacks) : Headless
      if h = @@live
        raise Refusal.new("a headless app is live (#{h.handle}): drop it before starting another")
      end
      h = new(cb)
      @@live = h
      h
    end

    private def initialize(cb : LibCrymbleUI::Callbacks)
      @host = Host.new(cb)
      app = HostApp.new(@host)
      @start_layouts = CrymbleUI::Widget::Counters.full_layouts
      @counters = CrymbleUI::Testing::PerfCounters.open
      @start = @counters.read
      app.counters = @counters if @counters.open?
      @session = Headless.session(app, @counters)
      @handle = (@@handles += 1)
    end

    # The app's session; a start that fails ends the host, cancels the app's timers and closes the counters. A failure
    # the first frame recovered from (crymbleui swallows a frame's exception: a custom widget's failed measure or paint)
    # fails it too
    protected def self.session(app : HostApp, counters : CrymbleUI::Testing::PerfCounters) : Session
      s = Session.new(app)
      if f = app.host.failure
        s.close
        raise Refusal.new(f)
      end
      s
    rescue ex
      app.host.finish
      app.cancel_timers
      counters.close
      raise ex
    end

    def app : HostApp
      @host.app
    end

    # An act: 0 done, 1 a callback failed (the foreign side keeps the failure; reported once), a raise otherwise
    def act(code : UInt32, target : String, arg : Bytes) : Int32
      if f = @host.failure
        raise Refusal.new("the app failed before: #{f}")
      end
      begin
        @session.act(code, target, arg)
      rescue ex
        raise ex unless @host.failure
      end
      @host.failure ? 1 : 0
    ensure
      finish if ending?
    end

    # The counters record (host/docs/dump_format.md, "The boundary", query 7), each an i64 since the start: builds,
    # actions, custom widgets measured, painted, matrix cells made, the instructions of this pinned thread (-1 where the
    # counters do not open), of them in builds, the bytes this thread asked the GC for; then crymbleui's own: widgets
    # laid out (`Widget::Counters.full_layouts`), primitives drawn (the test renderer's); the calls the foreign side
    # made back into crymbleui (queries, methods, commands); the instructions in custom widgets' measures, in their
    # paints (-1 where not counted); the matrix structures asked, the events that told matrix cells left, the functions'
    # answers asked, the tiles of matrix spans asked, the matrix adapter defs' answers asked
    def counters_record : Bytes
      w = Writer.new
      now = @counters.read
      instructions = now.exact_instructions >= 0 && @start.exact_instructions >= 0 ? now.exact_instructions - @start.exact_instructions : -1_i64
      counted = ->(v : Int64) { @counters.open? ? v : -1_i64 }
      [@host.builds, @host.actions, @host.measures, @host.paints, @host.cells, instructions, counted.call(app.build_instructions),
       now.gc_bytes - @start.gc_bytes, (CrymbleUI::Widget::Counters.full_layouts - @start_layouts).to_i64,
       @session.driver.renderer.primitive_count.to_i64, @host.calls.count, counted.call(@host.measure_instructions),
       counted.call(@host.paint_instructions), @host.structures, @host.cells_left, @host.answers, @host.spans, @host.grid_answers].each { |v| w.i64(v) }
      w.to_slice
    end

    # The bytes live in the GC's heap after a full collection (what a leak keeps; the heap size also holds garbage
    # and free space), an i64. Apart from the counters record, whose reads must stay cheap: it collects
    def self.gc_live_record : Bytes
      GC.collect
      st = GC.stats
      Writer.new.tap(&.i64((st.heap_size - st.free_bytes).to_i64)).to_slice
    end

    # The app ends: its timers cancelled, its tree released - crymbleui commits a matrix's open edit through its
    # adapter then, a callback, as a Crystal app's commit reaches its adapter -, then no callback of it is called again,
    # its counters closed
    def finish : Nil
      return unless @@live.same?(self)
      @@live = nil
      app.cancel_timers
      begin
        @session.close
      ensure
        @host.finish
        @counters.close
      end
    end
  end

  # THE WINDOW: `CrymbleUI.run` of a HostApp, its loop with the globals a Crystal app gets. 0 when the window closes,
  # 1 when a callback failed (the app quit at its failure); a raise when there is no window
  module Windowed
    def self.run(cb : LibCrymbleUI::Callbacks) : Int32
      {% if flag?(:linux) %}
        raise Refusal.new("no display: DISPLAY is not set") if ENV["DISPLAY"]?.presence.nil?
      {% end %}
      host = Host.new(cb)
      begin
        CrymbleUI.run(HostApp.new(host))
      rescue ex
        raise ex unless host.failure # a timer's failure leaves the loop: the window has quit for it
      ensure
        host.finish
      end
      host.failure ? 1 : 0
    end
  end
end
