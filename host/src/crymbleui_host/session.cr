require "./wire"
require "./target"
require "./test_window"

# A SESSION: one app run headless, as the testing API runs it and as the goldens are made - fresh crymbleui globals,
# the clock held (and the local wall time it shows: `local_now`), the first build giving the window's size (as
# `CrymbleUI.run` takes it), a testing Driver of that size with pixels, the log of the text drawn and the log of the
# images drawn (each kept until it is asked: a session never asked keeps every string and image draw, so a measure of
# the heap asks them first), and the count of the quits the app asked for (crymbleui's quit
# callback: headless no window closes, so the tree carries it; a foreign app's failure quits too, and is not counted).
# Both halves of a comparison (a foreign app through the boundary, its Crystal twin) play in a Session, so they start
# alike and act alike. A session can move into a real window (`open_window`): from then on its frames are drawn and its
# pixels read there (TestWindow), its acts settle there, typed text goes through the window's keyboard dispatch and an
# advance runs the timers as headless; the Driver's reads stay (they read the tree); press is refused (the Driver
# parses its chord, privately).
module CrymbleUIHost
  class Session
    getter app : CrymbleUI::App
    getter driver : CrymbleUI::Testing::Driver
    @log = [] of {String, Float64}
    @images = [] of {String, CrymbleUI::Rect, CrymbleUI::Color}
    @quits = 0
    @rebuilt = 0
    @window : TestWindow? = nil
    @headless_frames = 0 # the headless renderer's frames when the window opened
    # where the mouse holds a drag (`hold`) until its release
    @held : CrymbleUI::Vec2? = nil
    # the instant crymbleui's clock is held at from the live session's start (nil: no session holds it)
    @@held_at : Time::Instant? = nil

    # THE LOCAL WALL TIME A SESSION SHOWS (`Host::Queries#local_time`; the goldens' `Time.local`): 2000-01-15 12:00:00
    # in the machine's zone - far from any change of zone, so the same digits print in every zone - at the session's
    # start, moved on by crymbleui's clock alone (an `advance`, the testing Driver's step before each press): a test
    # reads the same time on any machine at any load
    def self.local_epoch : Time
      Time.local(2000, 1, 15, 12, 0, 0)
    end

    # The local wall time the live session shows; nil when no session holds the clock (a window shows the real one)
    def self.local_now : Time?
      @@held_at.try { |at| local_epoch + (CrymbleUI::Clock.now - at) }
    end

    def initialize(@app : CrymbleUI::App)
      Session.fresh_globals
      CrymbleUI::Clock.set(@@held_at = Time.instant)
      CrymbleUI::Testing::TestRenderBackend.text_log = @log
      CrymbleUI::Testing::TestRenderBackend.image_log = @images
      @rebuilt = CrymbleUI::App.rebuild_count
      @app.build_tree
      window = @app.root.as?(CrymbleUI::Window) || raise Refusal.new("the build's root is a #{@app.root.class.name}, not a window")
      @driver = CrymbleUI::Testing::Driver.new(@app, window.width, window.height)
      count_quits
    end

    # The builds the app made since the session started: its first (`build_tree`) and every rebuild since (crymbleui's
    # process-wide count); a foreign app's are its build callbacks, as the host counts them
    def builds : Int32
      1 + (CrymbleUI::App.rebuild_count &- @rebuilt)
    end

    # The app's quits counted, not obeyed (the window's start makes them close it)
    private def count_quits : Nil
      @app.quit_callback = -> { @quits += 1 unless failed?; nil }
    end

    # Whether the app has failed, as the app says it (a foreign app's `failed?`: its failure quits it too, and that
    # quit is not counted); an app without the question never fails here. Asked, not typed: the goldens' program loads
    # the session without the foreign app
    private def failed? : Bool
      app = @app
      app.responds_to?(:failed?) ? app.failed? : false
    end

    # The globals a headless app finds, made new: nothing of an app before it reaches this one
    def self.fresh_globals : Nil
      CrymbleUI::Widget.font = CrymbleUI::Testing::TestFont.new
      CrymbleUI::Widget.clipboard = CrymbleUI::Testing::TestClipboard.new
      CrymbleUI::Widget.scheduler = CrymbleUI::Scheduler.new
      CrymbleUI::Widget.focus_manager = CrymbleUI::FocusManager.new
      CrymbleUI::Widget.shortcut_manager = CrymbleUI::ShortcutManager.new
      CrymbleUI::FontSizing.reset_zoom
      CrymbleUI::Theme.set(:light)
      CrymbleUI::Layer.clear_registry
      CrymbleUI::WindowPanel.clear_registry
      CrymbleUI::Popup.clear_registry
    end

    # Act `code` (the boundary's act codes) on `target` with `arg`
    def act(code : UInt32, target : String, arg : Bytes) : Nil
      case code
      when 1
        raise Refusal.new("click: its argument is nothing or two f64 (x, y from the target's top left)") unless arg.empty? || arg.size == 16
        Target.parse(target).click(self, arg.empty? ? nil : CrymbleUI::Vec2.new(Session.f64(arg[0, 8]), Session.f64(arg[8, 8])))
      when 2 then Target.parse(target).type(self, Session.text(arg))
      when 3 then Target.parse(target).wheel(self, Session.f64(arg))
      when 4
        raise Refusal.new("press: not in a real window (crymbleui's testing Driver parses the chord, privately: Driver#chord_events)") if @window
        @driver.press(Session.text(arg))
      when 5 then advance(Session.f64(arg))
      when 6
        @app.request_rebuild
        settle
      when 7  then Target.parse(target).drag(self, Target.parse(Session.text(arg)))
      when 8  then Target.parse(target).wheel(self, Session.f64(arg), shift: true)
      when 9  then resize(Session.size(arg))
      when 10 then open_window
      when 11 then close_window(target)
      when 12 then close_panel(Target.parse(target))
      when 13
        raise Refusal.new("hold: a drag is held already (release it first)") if @held
        @held = Target.parse(target).hold(self, Target.parse(Session.text(arg)))
      when 14 then release
      when 15
        raise Refusal.new("hover: takes no argument") unless arg.empty?
        Target.parse(target).hover(self)
      else raise Refusal.new("no act #{code} (1 click, 2 type, 3 wheel, 4 press, 5 advance, 6 rebuild, 7 drag, 8 shift wheel, 9 resize, 10 window, 11 close, 12 close a panel, 13 hold, 14 release, 15 hover)")
      end
    ensure
      # A window renderer empties this list every frame, the headless one never: kept, it holds every rebuild's dead widgets
      CrymbleUI::LayerRenderer.painted_widgets.clear
    end

    # The release of the drag `hold` holds, where the mouse is (the real mouse path, App#handle_mouse_up): the drop
    # target under it takes the drag when it accepts it, else nothing does; settled. Refused when no drag is held
    private def release : Nil
      at = @held || raise Refusal.new("release: no drag is held (hold one first)")
      @held = nil
      @app.handle_mouse_up(at)
      settle
    end

    # Render until nothing changes, in the window when the session is in one
    def settle : Nil
      @window ? @window.not_nil!.settle : @driver.settle
    end

    # Type `text` to what holds the keyboard: Driver#type, or in a real window the Driver's checks, then the window's own
    # keyboard dispatch (a handler that raises fails it, as headless)
    def type(text : String) : Nil
      if window = @window
        # the Driver's checks, in its words
        holder = CrymbleUI::Widget.focus_manager.focused_widget
        raise ArgumentError.new("nothing holds the keyboard - click where the text should go first") unless holder
        unless holder.takes_keyboard?
          raise ArgumentError.new("#{holder.id ? holder.id.inspect : "a #{holder.class.name}"} holds the keyboard but is disabled - it hears nothing")
        end
        window.type(text)
      else
        @driver.type(text)
      end
    end

    # Let `seconds` pass on crymbleui's clock: the timers due run, then it settles (headless, or in the real window)
    private def advance(seconds : Float64) : Nil
      if window = @window
        window.advance(seconds)
      else
        @driver.advance(seconds)
      end
    end

    # The window made `width` x `height`, as a user's resize: the headless window buffer, or the real window
    private def resize(size : {Int32, Int32}) : Nil
      if window = @window
        window.resize(*size)
      else
        @driver.renderer.resize(*size)
        @driver.settle
      end
    end

    # The window's close button: crymbleui's close request (`App#handle_close_request`: the app's `on_closed`, else it
    # quits - counted, as every quit), settled. It names no widget: a target is refused (a panel's close is its own act)
    private def close_window(target : String) : Nil
      raise Refusal.new("close: the window's close button takes no target, not #{target.inspect}") unless target.empty?
      @app.handle_close_request
      settle
    end

    # A panel's close button pressed, as crymbleui's testing Driver presses it (`Driver#close_panel`, which finds the
    # panel by its id): the panel the target names, refused when it is no window panel, has no id, or its id finds
    # another widget first (a duplicate id: the Driver would act on that one); crymbleui's own refusals (no close
    # button, covered) as it raises them. Headless only: the Driver delivers the press to its own renderer
    private def close_panel(t : Target) : Nil
      raise Refusal.new("close #{t}: not in a real window (crymbleui's testing Driver presses the close button)") if @window
      w = t.resolve(@app)
      panel = w.as?(CrymbleUI::WindowPanel) || raise Refusal.new("close #{t}: a #{w.class.name.split("::").last}, not a window panel")
      id = panel.id || raise Refusal.new("close #{t}: the panel has no id (crymbleui's testing Driver finds a panel by its id)")
      raise Refusal.new("close #{t}: its id #{id.inspect} finds another widget first (crymbleui's testing Driver finds a panel by its id)") unless @driver.find(id).same?(panel)
      @driver.close_panel(id)
    end

    # The app shown in a real window from here on, at the build's window size: the headless surfaces let go
    # (App#reset_all_caches), the window started on the app as a window renderer starts one, settled
    private def open_window : Nil
      raise Refusal.new("the app is in a window already") if @window
      {% if flag?(:linux) %}
        raise Refusal.new("no display: DISPLAY is not set") if ENV["DISPLAY"]?.presence.nil?
      {% end %}
      w = @app.root.as(CrymbleUI::Window)
      # as the app's own window opens (crymbleui's run): title, size and whether it may be resized, read here, once
      window = TestWindow.new(width: w.width, height: w.height, title: w.title, resizable: w.resizable)
      @app.reset_all_caches
      @window = window
      @headless_frames = @driver.renderer.render_frame_count
      window.start(@app)
      count_quits
      window.settle
    end

    # The text drawn since the last ask: strings and their sizes
    def text_log : Array({String, Float64})
      log = @log.dup
      @log.clear
      log
    end

    # The images drawn since the last ask: crymbleui's test backend's record of each, as its `paint_image` was asked -
    # the source's identity (its key; for embedded bytes the key with their size and FNV-1a 64 digest), the
    # destination rect, the tint. Headless an image is laid out and logged, none of its pixels drawn; in a real window
    # the window's backend draws them and logs none
    def image_log : Array({String, CrymbleUI::Rect, CrymbleUI::Color})
      log = @images.dup
      @images.clear
      log
    end

    # The widget tree as crymbleui names it: `window <width>x<height> <title> quits <n>` (the window's size now - a
    # resize's -, the title quoted, the quits the app asked for), then ` not resizable` when the build's window asked
    # for an OS window the user cannot resize (crymbleui's `Window#resizable`, read when the OS window opens; the last
    # build's, as the title), then ` in a real window` when the app is shown in one;
    # then every widget's path id, one a line, in tree order (the window tree, then its overlays: where a target is
    # looked for)
    def tree : String
      String.build do |io|
        if w = @app.root.as?(CrymbleUI::Window)
          width, height = @window.try(&.size) || {@driver.renderer.backend.width, @driver.renderer.backend.height}
          io << "window " << width << 'x' << height << ' ' << w.title.inspect << " quits " << @quits
          io << " not resizable" unless w.resizable
          io << (in_a_window? ? " in a real window\n" : '\n')
        end
        Target.roots(@app).each { |r| r.find_all { true }.each { |x| io << x.path_id << '\n' } }
      end
    end

    # Whether the app is shown in a real window: the window open, and the headless renderer has drawn no frame since it
    # opened. Then every layer's surface is the window's: a renderer makes a layer's surface only in its own frames,
    # and the opening let go of the headless ones (App#reset_all_caches)
    private def in_a_window? : Bool
      !!@window.try(&.open?) && @driver.renderer.render_frame_count == @headless_frames
    end

    # The window's pixels, RGBA row by row (a pixel never drawn: 0, 0, 0, 0); in a real window the frame it showed last
    def pixels : Bytes
      @window.try { |w| return w.pixels }
      b = @driver.renderer.backend
      buf = Bytes.new(b.width * b.height * 4)
      b.height.times do |y|
        b.width.times do |x|
          next unless c = b.get_pixel(x, y)
          i = (y * b.width + x) * 4
          buf[i], buf[i + 1], buf[i + 2], buf[i + 3] = c.r, c.g, c.b, c.a
        end
      end
      buf
    end

    # The text log as the boundary carries it: u32 count, then each string and its size
    def self.encode_log(log : Array({String, Float64})) : Bytes
      w = Writer.new
      w.u32(log.size.to_u32)
      log.each { |(s, size)| w.str(s); w.f64(size) }
      w.to_slice
    end

    # The image log as the boundary carries it: u32 count, then each image's identity (a string), its rect (four f64:
    # x, y, width, height) and its tint (four u8: r, g, b, a)
    def self.encode_images(log : Array({String, CrymbleUI::Rect, CrymbleUI::Color})) : Bytes
      w = Writer.new
      w.u32(log.size.to_u32)
      log.each do |(key, r, c)|
        w.str(key)
        {r.x, r.y, r.width, r.height}.each { |v| w.f64(v) }
        {c.r, c.g, c.b, c.a}.each { |v| w.u8(v) }
      end
      w.to_slice
    end

    # The app is done with: its tree released, the log and the clock let go
    def close : Nil
      @window.try(&.close)
      CrymbleUI::Testing::TestRenderBackend.text_log = nil if CrymbleUI::Testing::TestRenderBackend.text_log.same?(@log)
      CrymbleUI::Testing::TestRenderBackend.image_log = nil if CrymbleUI::Testing::TestRenderBackend.image_log.same?(@images)
      @app.release
      CrymbleUI::Clock.reset
      @@held_at = nil
    end

    def self.text(arg : Bytes) : String
      s = String.new(arg)
      raise Refusal.new("the act's text is not UTF-8") unless s.valid_encoding?
      s
    end

    def self.f64(arg : Bytes) : Float64
      raise Refusal.new("the act's number is 8 bytes, not #{arg.size}") unless arg.size == 8
      IO::ByteFormat::LittleEndian.decode(Float64, arg)
    end

    # A size: two i32, width and height, each at least 1
    def self.size(arg : Bytes) : {Int32, Int32}
      raise Refusal.new("the act's size is 8 bytes, not #{arg.size}") unless arg.size == 8
      w, h = IO::ByteFormat::LittleEndian.decode(Int32, arg[0, 4]), IO::ByteFormat::LittleEndian.decode(Int32, arg[4, 4])
      raise Refusal.new("a window of #{w}x#{h}: each side at least 1") unless w >= 1 && h >= 1
      {w, h}
    end

    def self.f64_bytes(v : Float64) : Bytes
      Bytes.new(8).tap { |b| IO::ByteFormat::LittleEndian.encode(v, b) }
    end
  end
end
