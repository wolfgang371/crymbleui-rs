require "./spec_helper"
require "../src/crymbleui_host/session"

private alias Target = CrymbleUIHost::Target

private def todo : CrymbleUIHost::Session
  CrymbleUIHost::Session.new(Twins::Todo.new)
end

private def refused(message : Regex, &) : Nil
  ex = expect_raises(CrymbleUIHost::Refusal) { yield }
  ex.message.not_nil!.should match message
end

private class Segments < CrymbleUI::App
  def build : CrymbleUI::Widget
    window("s", 200, 100) do
      hstack do
        button("Go", id: "go") { }
        button("Stop") { }
      end
      vstack do
        3.times { |i| button("x") { } }
        text("Item #3")
      end
    end
  end
end

private class Slashes < CrymbleUI::App
  def build : CrymbleUI::Widget
    window("s", 200, 100) do
      vstack do
        button("a/b") { }
        button("Label", id: "both") { }
        separator
        text("x/y/z")
      end
    end
  end
end

private class Checks < CrymbleUI::App
  def build : CrymbleUI::Widget
    window("c", 200, 100) do
      vstack do
        checkbox("Option 1 (false)", checked: false) { }
        checkbox("Option 2 (true)", checked: true) { }
      end
    end
  end
end

private class OneCell
  include CrymbleUI::Widgets::VirtualMatrix::HeaderlessMatrixAdapter

  def row_count : Int32
    1
  end

  def col_count : Int32
    1
  end

  def cell_paint(row : Int32, col : Int32) : CrymbleUI::Widget
    CrymbleUI::Text.new("cell")
  end
end

private class Drops < CrymbleUI::App
  @cells = OneCell.new
  getter dropped = [] of String
  getter at = [] of CrymbleUI::Vec2
  @last = "(none)"

  def build : CrymbleUI::Widget
    window("d", 360, 200) do
      vstack do
        hstack(spacing: 10.0) do
          draggable(data: CrymbleUI::TextDragData.new("Note")) { text("Note") }
          draggable(data: CrymbleUI::TextDragData.new("Off"), id: "off") { text("Off") }.enabled = false
          text("Loose")
          drop_zone(accept_types: ["text"], on_drop: ->(d : CrymbleUI::DragData, p : CrymbleUI::Vec2) {
            @dropped << "texts #{d.display_text}"
            @at << p
            @last = "texts #{d.display_text}"
            request_rebuild
            nil
          }) { text("Texts") }
          drop_zone(accept_types: ["file"], on_drop: ->(d : CrymbleUI::DragData, _p : CrymbleUI::Vec2) { @dropped << "files #{d.display_text}"; nil }) { text("Files") }
        end
        combo_box(items: ["a", "b"], id: "combo") { }
        text(@last, id: "last")
        widget(CrymbleUI::VirtualMatrix.new(adapter: @cells, id: "grid"))
      end
    end
  end
end

describe "a target" do
  it "is a key, an ordinal after it, or a quoted key" do
    {"inc" => {"inc", nil}, "Text#3" => {"Text", 3}, %("Item #3") => {"Item #3", nil}, %("Item #3"#2) => {"Item #3", 2},
     "a#b" => {"a#b", nil}}.each do |text, (key, nth)|
      t = Target.parse(text)
      {t.key, t.nth}.should eq({key, nth})
    end
    Target.parse(%("Item #3"#2)).to_s.should eq %("Item #3"#2)
    Target.parse("Text#3").to_s.should eq "Text#3"
  end

  it "refuses what names nothing" do
    refused(/no key/) { Target.parse("") }
    refused(/the quote does not close/) { Target.parse(%("Item)) }
    refused(/after the key comes #n or nothing/) { Target.parse(%("Item"x)) }
    refused(/ordinals count from 1/) { Target.parse("Text#0") }
  end

  it "names a widget by its path-id segment: its id, else its label, else its class" do
    a = CrymbleUIHost::Session.new(Segments.new).app
    Target.parse("go").resolve(a).as(CrymbleUI::Button).text.should eq "Go"
    Target.parse("Stop").resolve(a).as(CrymbleUI::Button).id.should be_nil
    Target.parse("HStack").resolve(a).should be_a CrymbleUI::HStack
    refused(/no widget is "Go"/) { Target.parse("Go").resolve(a) } # its id names it
  end

  it "takes crymbleui's own segment rule: Widget#path_id minus its parent's, whatever the widget names" do
    a = CrymbleUIHost::Session.new(Slashes.new).app
    all = a.root.not_nil!.find_all { true }
    all.size.should eq 6
    all.each do |w|
      ((p = w.parent) ? "#{p.path_id}/#{Target.segment(w)}" : Target.segment(w)).should eq w.path_id
    end
    Target.parse("a/b").resolve(a).as(CrymbleUI::Button).id.should be_nil        # a label with a slash
    Target.parse("both").resolve(a).as(CrymbleUI::Button).text.should eq "Label" # an id before a label
    refused(/no widget is "Label"/) { Target.parse("Label").resolve(a) }
    Target.parse("separator").resolve(a).should be_a CrymbleUI::Separator # the label crymbleui gives it
    Target.parse("VStack").resolve(a).should be_a CrymbleUI::VStack       # neither id nor label: its class
    Target.parse("x/y/z").resolve(a).as(CrymbleUI::Text).text.should eq "x/y/z"
  end

  it "takes the n-th of a shared segment in tree order, and refuses a bare shared one naming the ordinals" do
    a = CrymbleUIHost::Session.new(Segments.new).app
    xs = a.root.not_nil!.find_all { |w| w.is_a?(CrymbleUI::Button) && w.id.nil? && w.as(CrymbleUI::Button).text == "x" }
    Target.parse("x#2").resolve(a).should be xs[1]
    refused(/x: 3 widgets are "x"; name one as x#1..#3/) { Target.parse("x").resolve(a) }
    refused(/x#4: 3 widgets are "x"/) { Target.parse("x#4").resolve(a) }
    refused(/nope: no widget is "nope"/) { Target.parse("nope").resolve(a) }
    Target.parse(%("Item #3")).resolve(a).as(CrymbleUI::Text).text.should eq "Item #3"
    refused(/Item #3: 0 widgets are "Item "/) { Target.parse("Item #3").resolve(a) } # unquoted: key and ordinal
    # a text is named by what it shows
    Target.parse("Item C").resolve(todo.app).as(CrymbleUI::Text).text.should eq "Item C"
  end

  it "names what is near a key that names nothing: what shows it, what holds it, else every target" do
    c = CrymbleUIHost::Session.new(Checks.new).app
    refused(/no widget is "Option 1 \(false\)"; near it: checkbox#1 \(shows "Option 1 \(false\)"\)\z/) do
      Target.parse("Option 1 (false)").resolve(c)
    end
    refused(/near it: checkbox#1 \(shows "Option 1 \(false\)"\), checkbox#2 \(shows "Option 2 \(true\)"\)\z/) do
      Target.parse("OPTION").resolve(c)
    end
    a = CrymbleUIHost::Session.new(Segments.new).app
    refused(/no widget is "Go"; near it: go \(shows "Go"\)\z/) { Target.parse("Go").resolve(a) }
    refused(/no widget is "stack"; near it: HStack, VStack\z/) { Target.parse("stack").resolve(a) }
    refused(/no widget is "nope"; there are Window, HStack, go, Stop, VStack, x#1..#3, "Item #3"\z/) do
      Target.parse("nope").resolve(a)
    end
  end

  it "clicks through the real mouse path, and refuses a click whose centre shows another widget" do
    s = todo
    Target.parse("inc").click(s)
    s.driver.text("count").should eq "Count: 1"
    # the list is 90 high: its last row is scrolled out of view, and its centre shows what is below the list
    refused(/del_f: its centre .* shows/) { Target.parse("del_f").click(s) }
    s.app.as(Twins::Todo).s.items.size.should eq 6
    Target.parse("list").wheel(s, -3.0)
    Target.parse("del_f").click(s)
    s.app.as(Twins::Todo).s.items.map(&.key).should eq %w[a b c d e]
  end

  it "types into what the click gave the keyboard" do
    s = todo
    Target.parse("name").type(s, "Ann")
    s.driver.text("hello").should eq "Hello, Ann"
  end

  it "drags the draggable at or above it onto the drop target at or above the other, and refuses a refused drop" do
    s = CrymbleUIHost::Session.new(app = Drops.new)
    Target.parse("Note").drag(s, Target.parse("Texts"))
    app.dropped.should eq ["texts Note"]
    refused(/drag Note onto Files: the drop was refused: a CrymbleUI::DropZoneBox does not accept \(a text drag\)/) do
      Target.parse("Note").drag(s, Target.parse("Files"))
    end
    refused(/Loose: no draggable at or above/) { Target.parse("Loose").drag(s, Target.parse("Texts")) }
    refused(/Loose: no drop target at or above/) { Target.parse("Note").drag(s, Target.parse("Loose")) }
    # after a refused drop, a drag lands again
    Target.parse("Note").drag(s, Target.parse("Texts"))
    app.dropped.should eq ["texts Note", "texts Note"]
  end

  it "drops at the drop target's centre, settled: what the drop wrote shows right after the act" do
    s = CrymbleUIHost::Session.new(app = Drops.new)
    zone = s.driver.app.root.not_nil!.find_all(&.is_a?(CrymbleUI::DropTarget)).first
    s.driver.text("last").should eq "(none)"
    Target.parse("Note").drag(s, Target.parse("Texts"))
    app.at.should eq [zone.viewport_bounds.center]
    s.driver.text("last").should eq "texts Note"
  end

  it "refuses a drag through a VirtualMatrix, which acts on the cell under the mouse" do
    s = CrymbleUIHost::Session.new(app = Drops.new)
    refused(/drag Note onto grid goes through a VirtualMatrix/) { Target.parse("Note").drag(s, Target.parse("grid")) }
    refused(/drag grid onto Texts goes through a VirtualMatrix/) { Target.parse("grid").drag(s, Target.parse("Texts")) }
    app.dropped.should be_empty
  end

  it "is a user's drag: a source that does not act drags nothing, and the press dismisses an open popup first" do
    s = CrymbleUIHost::Session.new(app = Drops.new)
    refused(/drag Off onto Texts: the draggable "off" is disabled/) { Target.parse("Off").drag(s, Target.parse("Texts")) }
    app.dropped.should be_empty
    window = s.driver.app.root.as(CrymbleUI::Window)
    Target.parse("combo").click(s)
    window.overlays.size.should eq 1
    # a refused drop: nothing rebuilds, so only the press closes the list
    refused(/the drop was refused/) { Target.parse("Note").drag(s, Target.parse("Files")) }
    window.overlays.should be_empty
    Target.parse("Note").drag(s, Target.parse("Texts"))
    app.dropped.should eq ["texts Note"]
  end
end

private class Counter < CrymbleUI::App
  property count = 0

  def build : CrymbleUI::Widget
    window("c", 200, 100) do
      vstack do
        text("Count: #{@count}", id: "count")
        button("Inc", id: "inc") { @count += 1; request_rebuild }
      end
    end
  end
end

describe "a session's acts" do
  # A window empties crymbleui's list of the widgets its frame painted every frame; a session that did not would keep
  # every rebuild's dead widgets, and all they reach, for as long as it runs
  it "keep no painted widget past an act, however many rebuilds they repaint" do
    s = CrymbleUIHost::Session.new(app = Counter.new)
    s.text_log
    50.times { s.act(1, "inc", Bytes.empty) }
    app.count.should eq 50
    s.text_log.map(&.[0]).should contain "Count: 50" # the acts repainted
    CrymbleUI::LayerRenderer.painted_widgets.size.should eq 0
    s.close
  end
end

private class Panels < CrymbleUI::App
  getter builds = 0

  # panels_demo's count: the previous build's tree, its panels not closed
  def open : Int32
    return 3 unless r = @root
    r.find_all(&.is_a?(CrymbleUI::WindowPanel)).count { |p| !p.as(CrymbleUI::WindowPanel).closed }
  end

  def build : CrymbleUI::Widget
    @builds += 1
    window("p", 400, 300) do
      text("open #{open}", id: "open")
      window_panel("Tools", x: 10.0, y: 40.0, width: 150.0, height: 100.0, id: "tools") { text("t") }
      window_panel("Fixed", x: 200.0, y: 40.0, width: 150.0, height: 100.0, closeable: false, id: "fixed") { text("f") }
      window_panel("Plain", x: 10.0, y: 160.0, width: 150.0, height: 100.0) { text("p") }
    end
  end
end

# An app with its own close handler (`on_closed`, crymbleui's App-level one), and two panels of one id
private class Guarded < CrymbleUI::App
  getter asked = 0

  def build : CrymbleUI::Widget
    window("g", 400, 300) do
      on_closed { @asked += 1 } # it does not quit: the app's own answer to the window's close button
      window_panel("A", x: 10.0, y: 40.0, width: 150.0, height: 100.0, id: "p") { text("first") }
      window_panel("B", x: 200.0, y: 40.0, width: 150.0, height: 100.0, id: "p") { text("second") }
      text("a text", id: "q") # before a panel of the same id: the Driver's find answers the text
      window_panel("C", x: 10.0, y: 160.0, width: 150.0, height: 100.0, id: "q") { text("third") }
    end
  end

  def panels_closed : Array({String, Bool})
    root.not_nil!.find_all(&.is_a?(CrymbleUI::WindowPanel)).map { |p| p = p.as(CrymbleUI::WindowPanel); {p.title, p.closed} }
  end
end

describe "the act close" do
  it "closes a panel as its close button does: closed, and the rebuild it asks for shows it" do
    s = CrymbleUIHost::Session.new(app = Panels.new)
    s.driver.find("open").as(CrymbleUI::Text).text.should eq "open 3"
    builds = app.builds
    s.act(12, "tools", Bytes.empty)
    s.driver.find("tools").as(CrymbleUI::WindowPanel).closed.should be_true
    app.builds.should eq builds + 1
    s.driver.find("open").as(CrymbleUI::Text).text.should eq "open 2" # the tree before the rebuild counted
    s.tree.lines.first.should eq %(window 400x300 "p" quits 0)
    s.close
  end

  it "without a target is the window's close: the app's close request, which quits an app without on_closed" do
    s = CrymbleUIHost::Session.new(Panels.new)
    s.act(11, "", Bytes.empty)
    s.tree.lines.first.should eq %(window 400x300 "p" quits 1)
    s.close
  end

  it "without a target runs the app's on_closed instead, which does not quit" do
    s = CrymbleUIHost::Session.new(app = Guarded.new)
    s.act(11, "", Bytes.empty)
    app.asked.should eq 1
    s.tree.lines.first.should eq %(window 400x300 "g" quits 0)
    s.close
  end

  it "keeps the window's close and a panel's apart: a target to the window's, none to a panel's, refused" do
    s = CrymbleUIHost::Session.new(Panels.new)
    refused(/close: the window's close button takes no target, not "tools"/) { s.act(11, "tools", Bytes.empty) }
    refused(/target "": no key/) { s.act(12, "", Bytes.empty) }
    s.driver.find("tools").as(CrymbleUI::WindowPanel).closed.should be_false
    s.tree.lines.first.should eq %(window 400x300 "p" quits 0)
    s.close
  end

  it "refuses what is no closeable panel with an id, in crymbleui's words where they are its" do
    s = CrymbleUIHost::Session.new(Panels.new)
    refused(/close open: a Text, not a window panel/) { s.act(12, "open", Bytes.empty) }
    refused(/close Plain: the panel has no id/) { s.act(12, "Plain", Bytes.empty) }
    expect_raises(ArgumentError, /"fixed" has no close button/) { s.act(12, "fixed", Bytes.empty) }
    refused(/no widget is "nope"/) { s.act(12, "nope", Bytes.empty) }
    s.close
  end

  it "refuses a panel whose id finds another widget first (crymbleui's Driver finds a panel by its id)" do
    s = CrymbleUIHost::Session.new(app = Guarded.new)
    refused(/close p#2: its id "p" finds another widget first/) { s.act(12, "p#2", Bytes.empty) }
    refused(/close q#2: its id "q" finds another widget first/) { s.act(12, "q#2", Bytes.empty) } # a text
    app.panels_closed.should eq [{"A", false}, {"B", false}, {"C", false}]
    s.act(12, "p#1", Bytes.empty) # the first: the one its id finds
    app.panels_closed.should eq [{"A", true}, {"B", false}, {"C", false}]
    s.close
  end
end

private class Fixed < CrymbleUI::App
  def initialize(@resizable : Bool?)
  end

  def build : CrymbleUI::Widget
    r = @resizable
    if r.nil?
      window("f", 200, 100) { text("t") } # the builder's default
    else
      window("f", 200, 100, resizable: r) { text("t") }
    end
  end
end

describe "the tree's first line" do
  it "says ` not resizable` when the build's window was asked for a non-resizable OS window, nothing by default" do
    {nil => "", true => "", false => " not resizable"}.each do |r, said|
      s = CrymbleUIHost::Session.new(Fixed.new(r))
      s.tree.lines.first.should eq %(window 200x100 "f" quits 0#{said})
      s.close
    end
  end
end

describe "the acts a real window adds" do
  size = ->(w : Int32, h : Int32) { Bytes.new(8).tap { |b| IO::ByteFormat::LittleEndian.encode(w, b[0, 4]); IO::ByteFormat::LittleEndian.encode(h, b[4, 4]) } }

  it "resizes the headless window, refusing a side below 1 or a size not two i32" do
    s = todo
    s.act(9, "", size.call(200, 100))
    s.pixels.size.should eq(200 * 100 * 4)
    # the tree's first line says the window's size now (its build says 420x400), and no real window
    s.tree.lines.first.should eq %(window 200x100 "Todo" quits 0)
    refused(/each side at least 1/) { s.act(9, "", size.call(0, 100)) }
    refused(/8 bytes, not 4/) { s.act(9, "", Bytes.new(4)) }
    s.close
  end

  it "opens no window without a display" do
    s = todo
    display = ENV.delete("DISPLAY")
    begin
      refused(/no display/) { s.act(10, "", Bytes.empty) }
    ensure
      ENV["DISPLAY"] = display if display
    end
    s.close
  end
end
