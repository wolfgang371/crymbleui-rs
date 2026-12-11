require "crymble-ui"
require "crymble-ui/testing/test_renderer"
require "./wire"

lib LibCSFML
  # The window's back buffer copied into a texture (CSFML has it; crymbleui's binding leaves it out)
  fun sfTexture_updateFromRenderWindow(texture : Texture, render_window : RenderWindow, offset : Vector2u)
end

module CrymbleUIHost
  # An SFML surface (a layer's, a scratch, the window) that draws text, lines, circles and triangles as the headless
  # backend does - rendered by a TestRenderBackend, its ink drawn as an image - and everything else (rectangles, their
  # outlines, images, clears, the layers' composites and moves) as SFML does. The headless font is a stand-in (each
  # glyph two stripes by its code), and the two backends rasterise a line, a circle and a triangle's edge apart (a
  # vertical line one pixel over, edge pixels: measured), so a real window is comparable pixel for pixel with the
  # headless frame only so
  class HeadlessInk < CrymbleUI::CrSFMLBackend
    protected def paint_text(text : String, position : CrymbleUI::Vec2, color : CrymbleUI::Color, size : Float64) : Nil
      box = HeadlessGlyphs.box(text, size)
      ink(position.x, position.y, box.width, box.height) { |b, o| b.draw_text(text, position - o, color, size) }
    end

    protected def paint_line(x1 : Float64, y1 : Float64, x2 : Float64, y2 : Float64, color : CrymbleUI::Color,
                             width : Float64) : Nil
      ink({x1, x2}.min - width, {y1, y2}.min - width, (x2 - x1).abs + 2 * width, (y2 - y1).abs + 2 * width) do |b, o|
        b.draw_line(x1 - o.x, y1 - o.y, x2 - o.x, y2 - o.y, color, width)
      end
    end

    protected def paint_circle(center_x : Float64, center_y : Float64, radius : Float64, color : CrymbleUI::Color,
                               fill : Bool) : Nil
      ink(center_x - radius - 1, center_y - radius - 1, 2 * radius + 2, 2 * radius + 2) do |b, o|
        b.draw_circle(center_x - o.x, center_y - o.y, radius, color, fill)
      end
    end

    protected def paint_triangle(p1 : CrymbleUI::Vec2, p2 : CrymbleUI::Vec2, p3 : CrymbleUI::Vec2, color : CrymbleUI::Color) : Nil
      x, y = {p1.x, p2.x, p3.x}.min, {p1.y, p2.y, p3.y}.min
      ink(x, y, {p1.x, p2.x, p3.x}.max - x, {p1.y, p2.y, p3.y}.max - y) { |b, o| b.fill_triangle(p1 - o, p2 - o, p3 - o, color) }
    end

    # What the block draws into a transparent headless surface that covers the box at (x, y) of `width` x `height`,
    # drawn here as an image. The block draws at its coordinates less `o`, the surface's corner here: whole pixels, so
    # the headless rasteriser lands on the same pixels (the subtraction of a whole number is exact). The headless blend
    # over transparent leaves a colour times its alpha (white at alpha 85: 85,85,85,85); the window blends the image
    # by its alpha again, so each pixel is divided back first (255,255,255,85): translucent ink as headless shows it
    private def ink(x : Float64, y : Float64, width : Float64, height : Float64, & : CrymbleUI::RenderBackend, CrymbleUI::Vec2 -> Nil) : Nil
      o = CrymbleUI::Vec2.new(x.floor - 2, y.floor - 2)
      w, h = (width + 6).ceil.to_i, (height + 6).ceil.to_i
      b = CrymbleUI::Testing::TestRenderBackend.new(w, h, CrymbleUI::Color.new(0, 0, 0, 0))
      yield b, o
      image = SF::Image.new(w, h, SF::Color.new(0, 0, 0, 0))
      h.times { |py| w.times { |px| b.get_pixel(px, py).try { |c| image.set_pixel(px, py, straight(c)) } } }
      b.dispose
      sprite = SF::Sprite.new(SF::Texture.from_image(image))
      sprite.position = SF.vector2f(o.x.to_f32, o.y.to_f32)
      @target.active = true
      @target.draw(sprite)
    end

    # A pixel of the headless surface (its colour times its alpha) as straight alpha, rounded to the nearest
    private def straight(c : CrymbleUI::Color) : SF::Color
      return SF::Color.new(c.r, c.g, c.b, c.a) if c.a == 0 || c.a == 255
      a = c.a.to_u32
      un = ->(v : UInt8) { {(v.to_u32 * 255 + a // 2) // a, 255_u32}.min.to_u8 }
      SF::Color.new(un.call(c.r), un.call(c.g), un.call(c.b), c.a)
    end
  end

  # The headless backend, asked the box of a text it draws: its own (TestRenderBackend#text_box: its font's pitch and
  # line step, every line's ink inside)
  class HeadlessGlyphs < CrymbleUI::Testing::TestRenderBackend
    def self.box(text : String, size : Float64) : CrymbleUI::Rect
      b = new(1, 1, CrymbleUI::Color.new(0, 0, 0, 0))
      b.text_box(text, CrymbleUI::Vec2.new(0.0, 0.0), size).tap { b.dispose }
    end
  end

  # A REAL WINDOW for the testing API: the SFML renderer, driven by ticks (as crymbleui's own window parity programs
  # drive it), its surfaces HeadlessInk, the headless font and the headless window background (white unless the app
  # names one), so that what it shows is what the headless frame of the same app in the same state shows. Its pixels
  # are the frame it showed last, read from the back buffer as it was handed to the window system. Of the window
  # system's events only a resize reaches the app: the acts are its input (typed text goes through the window's own
  # keyboard dispatch).
  class TestWindow < CrymbleUI::SFMLRenderer
    WHITE = CrymbleUI::Color.new(255, 255, 255, 255)
    @shown : Bytes | String = "the window has shown no frame" # the frame shown last, or why there is none
    @typed = Deque(LibCSFML::Event).new
    @raised : Exception? = nil # the first exception an event's handler raised since the last settle

    # Opened on a session's app, which keeps its scheduler, its focus and shortcut managers - its start and its first
    # frames ran there: its timers, its focus - where a window renderer makes new ones. Its timers run when the clock
    # is advanced (`advance`), as headless: the window's own scheduler, which its ticks run, holds none
    def initialize(width : Int32, height : Int32, title : String, resizable : Bool = true)
      scheduler, focus, shortcuts = CrymbleUI::Widget.scheduler, CrymbleUI::Widget.focus_manager, CrymbleUI::Widget.shortcut_manager
      super(width: width, height: height, title: title, resizable: resizable)
      CrymbleUI::Widget.scheduler = scheduler
      CrymbleUI::Widget.focus_manager = @focus_manager = focus
      CrymbleUI::Widget.shortcut_manager = @shortcut_manager = shortcuts
      @keyboard = CrymbleUI::KeyboardDispatch.new(focus, shortcuts)
    end

    def create_layer_backend(width : Int32, height : Int32) : CrymbleUI::RenderBackend
      HeadlessInk.acquire(width, height, @default_font)
    end

    def create_scratch_backend(width : Int32, height : Int32) : CrymbleUI::RenderBackend
      HeadlessInk.acquire(width, height, @default_font)
    end

    # The window opened and the app started in it, as SFMLRenderer#start does; the app keeps the session's clipboard
    # (never the desktop's)
    def start(app : CrymbleUI::App) : Nil
      clipboard = CrymbleUI::Widget.clipboard
      super
      CrymbleUI::Widget.clipboard = clipboard
      @window_backend = HeadlessInk.window(@window.not_nil!, @default_font)
      reload_font_for_zoom
    end

    protected def reload_font_for_zoom
      CrymbleUI::Widget.font = CrymbleUI::Testing::TestFont.new
    end

    def clear_window_background
      window_backend.clear(@app.try(&.app_background_color) || WHITE)
    end

    # Tick until five ticks in a row render nothing (a tick drains the window's events too); then an exception an
    # event's handler raised is raised, as the headless Driver raises it
    def settle : Nil
      idle = 0
      1000.times do
        idle = tick ? 0 : idle + 1
        if idle >= 5
          raised, @raised = @raised, nil
          raise raised if raised
          return
        end
        sleep 2.milliseconds
      end
      raise Refusal.new("the window did not settle in 1000 ticks")
    end

    # An event dispatched as the window renderer dispatches it, but an exception its handler raises is kept for the
    # settle to raise (the window renderer reports it and goes on: that would pass over a failed act)
    private def handle_event(event : LibCSFML::Event, app : CrymbleUI::App) : Bool
      handle_event_impl(event, app)
    rescue ex
      @raised ||= ex
      false
    end

    # The window made `width` x `height` by its window system, settled; a Refusal when it keeps another size
    def resize(width : Int32, height : Int32) : Nil
      window = @window.not_nil!
      window.size = SF::Vector2u.new(width.to_u32, height.to_u32)
      200.times do
        settle
        return if window_backend.width == width && window_backend.height == height
      end
      raise Refusal.new("the window is #{window_backend.width}x#{window_backend.height} (the window system's: #{window.size.x}x#{window.size.y}), not #{width}x#{height}")
    end

    # The window's size, as its surface has it
    def size : {Int32, Int32}
      {window_backend.width, window_backend.height}
    end

    # `text` typed as SFML delivers typing (crymbleui's `Testing::Keys.typed`), through the window's own keyboard
    # dispatch, settled
    def type(text : String) : Nil
      @typed.concat(CrymbleUI::Testing::Keys.typed(text))
      settle
    end

    # `seconds` passed on crymbleui's clock and the app's timers due run, as the headless Driver's advance; settled
    def advance(seconds : Float64) : Nil
      CrymbleUI::Clock.advance(seconds.seconds)
      CrymbleUI::Widget.scheduler.run_expired_timers
      settle
    end

    # The next event: what was typed, then the window system's next event that is a resize - the mouse and keyboard of
    # whoever sits at the display never reach the app (nor its focus and closing), so they cannot change what is seen
    protected def poll_event : LibCSFML::Event?
      @typed.shift? || begin
        while event = super
          return event if event.type.resized?
        end
      end
    end

    # The frame shown: read from the back buffer as it is handed to the window system (what `pixels` answers)
    protected def display_window : Nil
      @shown = read
      super
    end

    # A frame that raised is displayed as the back buffer stands (crymbleui's graceful degradation): no frame of the
    # app's, so `pixels` refuses it by name until a frame is shown again
    protected def present_after_failure : Nil
      @shown = "the window's last frame raised: it showed its back buffer as it stood, no frame of the app's"
      super
    end

    # The frame the window showed last, RGBA row by row, as it was handed to the window system; a Refusal when it has
    # shown none, or when its last frame raised. A Refusal too unless the back buffer reads back two probe colours it is
    # cleared to here (a diagnostic: it names a back buffer that cannot be read as such; that no blank frame passes
    # rests on the frame shown, which then cannot equal the headless one)
    def pixels : Bytes
      {CrymbleUI::Color.new(255, 0, 255, 255), CrymbleUI::Color.new(0, 255, 0, 255)}.each do |probe|
        window_backend.clear(probe)
        read.each_slice(4) do |px|
          next if px == [probe.r, probe.g, probe.b, probe.a]
          raise Refusal.new("the window's pixels cannot be read: cleared to #{probe.r},#{probe.g},#{probe.b}, it reads #{px.join(',')}")
        end
      end
      shown = @shown
      shown.is_a?(Bytes) ? shown : raise Refusal.new(shown)
    end

    private def read : Bytes
      window = @window.not_nil!
      texture = SF::Texture.new(window.size.x, window.size.y)
      LibCSFML.sfTexture_updateFromRenderWindow(texture, window, LibCSFML::Vector2u.new(x: 0_u32, y: 0_u32))
      image = texture.copy_to_image
      Bytes.new(image.pixels_ptr, window.size.x * window.size.y * 4).dup
    end

    # The window closed, the zoom callback its start set let go (a headless app after it finds none)
    def close : Nil
      close_window
      CrymbleUI::FontSizing.on_zoom_change = nil
    end
  end
end
