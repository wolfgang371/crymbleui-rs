require "./spec_helper"

# A session moved into a real window (act 10): what it does that headless does differently, or must not. Each example
# opens one window on the display and closes it; without a display it is pending

# A widget whose paint raises while `fails`
private class Boom < CrymbleUI::Widget
  include CrymbleUI::PrimitiveBuilder
  include CrymbleUI::LeafLayout

  reactive_property fails : Bool = false

  def initialize(fails : Bool)
    super(id: "boom")
    self.fails = fails
  end

  def perform_measure(constraints : CrymbleUI::BoxConstraints) : CrymbleUI::Size
    constraints.constrain(CrymbleUI::Size.new(40, 20))
  end

  def to_primitives(bounds : CrymbleUI::Rect) : Array(CrymbleUI::DrawPrimitive)
    raise "the paint raised" if fails
    primitives { fill_rect(CrymbleUI::Rect.new(0, 0, bounds.width, bounds.height), CrymbleUI::Color.new(0, 0x80, 0)) }
  end
end

private class Typing < CrymbleUI::App
  property raises = false, off = false, fails = false

  def build : CrymbleUI::Widget
    window("Typing", 200, 100) do
      vstack do
        text_input(id: "in") { |v| raise "the handler raised at #{v.inspect}" if raises }.enabled = !off
        widget(Boom.new(fails))
      end
    end
  end
end

# A disabled button: its label is translucent ink (crymbleui dims a disabled widget's text)
private class Dim < CrymbleUI::App
  def build : CrymbleUI::Widget
    window("Dim", 160, 60) do
      button("Disabled") { }.enabled = false
    end
  end
end

# The app in a session, in a real window when `window`
private def session(app : CrymbleUI::App, window : Bool, &) : Nil
  s = CrymbleUIHost::Session.new(app)
  begin
    s.act(10, "", Bytes.empty) if window
    yield s
  ensure
    s.close
  end
end

private def display! : Nil
  pending!("no display: DISPLAY is not set") unless ENV["DISPLAY"]?.presence
end

describe "a session in a real window" do
  it "fails a typed act whose handler raises, as headless" do
    display!
    {false, true}.each do |window|
      app = Typing.new
      session(app, window) do |s|
        app.raises = true
        expect_raises(Exception, %(the handler raised at "x")) { s.act(2, "in", "x".to_slice) }
      end
    end
  end

  it "refuses typing to a disabled holder in the headless Driver's words" do
    display!
    said = [false, true].map do |window|
      app = Typing.new
      message = nil
      session(app, window) do |s|
        CrymbleUIHost::Target.parse("in").click(s)
        app.off = true
        s.act(6, "", Bytes.empty)
        message = expect_raises(ArgumentError) { s.type("x") }.message
      end
      message
    end
    said.should eq [%("in" holds the keyboard but is disabled - it hears nothing)] * 2
  end

  it "draws translucent ink (a disabled button's label) as the headless frame does" do
    display!
    head, win = {false, true}.map do |window|
      px = Bytes.empty
      session(Dim.new, window) { |s| px = s.pixels.dup }
      px
    end
    head.size.should eq win.size
    differ = (0...head.size // 4).select { |i| head[i * 4, 4] != win[i * 4, 4] }
    first = differ.first?.try { |i| {i % 160, i // 160, head[i * 4, 4].to_a, win[i * 4, 4].to_a} }
    {differ.size, first}.should eq({0, nil})
  end

  it "refuses the pixels of a frame that raised by name, and reads the next frame shown" do
    display!
    app = Typing.new
    session(app, true) do |s|
      s.pixels.size.should eq(200 * 100 * 4)
      app.fails = true
      s.act(6, "", Bytes.empty)
      ex = expect_raises(CrymbleUIHost::Refusal) { s.pixels }
      ex.message.should eq "the window's last frame raised: it showed its back buffer as it stood, no frame of the app's"
      app.fails = false
      s.act(6, "", Bytes.empty)
      s.pixels.size.should eq(200 * 100 * 4)
    end
  end
end
