require "../twins/todo"

# What a user sees of an app: the window's pixels and the text drawn since the last look (strings and sizes)
module Arms
  def self.pixels(d : CrymbleUI::Testing::Driver) : Array(CrymbleUI::Color?)
    b = d.renderer.backend
    Array(CrymbleUI::Color?).new(b.width * b.height) { |i| b.get_pixel(i % b.width, i // b.width) }
  end

  # Runs `act` on the driver, returns the text it drew
  def self.drawn(d : CrymbleUI::Testing::Driver, & : -> Nil) : Array({String, Float64})
    log = CrymbleUI::Testing::TestRenderBackend.text_log = [] of {String, Float64}
    yield
    d.settle
    CrymbleUI::Testing::TestRenderBackend.text_log = nil
    log
  end
end
