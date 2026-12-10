# The small builds of the cross-check (tools/crosscheck.sh), written directly in crymbleui's DSL: the twins of
# rust/crymbleui/src/tests/crosscheck.rs's `Kinds`, `Variants`, `Picks`, `Images` and `Composed`, line for line, actions
# included.
module Twins
  include CrymbleUI # the DSL's names, as a Crystal app reads them

  class Kinds < CrymbleUI::App
    property clicks = 0
    property fruit = 0

    def build : CrymbleUI::Widget
      window("Kinds", 320, 260) do
        vstack(id: "main", spacing: 4, padding: 6, background_color: Color.new(240, 236, 220)) do
          text("given", id: "given", color: Color.new(200, 30, 30), background_color: Color.new(250, 250, 160), font_scale: 1)
          text("absent", id: "absent")
          hstack(spacing: 3) do
            button("Left", id: "left", text_align: TextAlign::Left, padding: 4, background_color: Color.new(180, 200, 255)) do
              @clicks += 1
              request_rebuild
            end
            text("clicks #{@clicks}", id: "clicks")
          end
          combo_box(id: "fruit", items: ["Apple", "Banana", "Cherry"], selected: @fruit, width: 140,
            text_background_colors: [Color.new(255, 220, 220), Color.white, Color.new(220, 255, 220)]) do |i, _v|
            @fruit = i
            request_rebuild
          end
          scroll_view(id: "strip", direction: ScrollDirection::Horizontal, max_width: 200) do
            hstack do
              8.times { |i| text("cell #{i}") }
            end
          end
          split(id: "split", ratios: [0.3, 0.7]) do
            text("one")
            text("two")
          end
        end
      end
    end
  end

  class Variants < CrymbleUI::App
    property entry = ""
    property log = [] of String
    property tri : Bool? = nil
    property flag = false

    def build : CrymbleUI::Widget
      state = (t = @tri).nil? ? CheckState::Indeterminate : t ? CheckState::Checked : CheckState::Unchecked
      window("Variants", 320, 220) do
        vstack(spacing: 4, padding: 4) do
          text_input(id: "entry", value: @entry, placeholder: "type", on_event: ->(v : String, e : TextInputEvent) {
            @log << "#{v}:#{e}"
            @entry = v
            request_rebuild
            nil
          })
          text(@log.join(" "), id: "log")
          checkbox("Tri", state: state, id: "tri") do
            @tri = (t = @tri).nil? ? true : t ? false : nil
            request_rebuild
          end
          checkbox("Flag", checked: @flag, id: "flag") do
            @flag = !@flag
            request_rebuild
          end
          menu_item("plain item", id: "item", shortcut: "Ctrl+K")
        end
      end
    end
  end

  # crosscheck.rs's `Note`: a drag of type "f" whose ghost shows "x"
  class FDrag < CrymbleUI::DragData
    def data_type : String
      "f"
    end

    def display_text : String?
      "x"
    end
  end

  # The `closes` case: the window's on_closed and a panel's, a multi-select combo_box with a summary
  class Closes < CrymbleUI::App
    @closes = 0
    @panel_closes = 0
    @picked = Set{0, 2}

    def build : CrymbleUI::Widget
      window("Closes", 320, 240) do
        on_closed { @closes += 1; request_rebuild }
        vstack(spacing: 4, padding: 4) do
          text("closes #{@closes} panel #{@panel_closes}", id: "count")
          combo_box(items: ["a", "b", "c"], selected: @picked, id: "multi", width: 140,
            summary: ->(s : Set(Int32)) { "#{s.size} picked" }) do |v|
            @picked = v
            request_rebuild
          end
        end
        window_panel("Tools", x: 10.0, y: 120.0, width: 200.0, height: 100.0, id: "tools") do
          on_closed { @panel_closes += 1; request_rebuild }
          text("t")
        end
      end
    end
  end

  class Picks < CrymbleUI::App
    property picked = Set(Int32).new
    property dropped = ""

    def build : CrymbleUI::Widget
      window("Picks", 320, 240) do
        vstack(spacing: 4, padding: 4) do
          combo_box(items: ["a", "b", "c"], selected: @picked, id: "multi", width: 140) do |v|
            @picked = v
            request_rebuild
          end
          text("picked {#{@picked.to_a.sort.join(", ")}}", id: "picked")
          hstack(spacing: 8) do
            draggable(data: FDrag.new, id: "file") { text("file") }
            drop_zone(accept_types: ["f"], id: "zone", on_drop: ->(d : CrymbleUI::DragData, p : CrymbleUI::Vec2) {
              @dropped = "#{d.data_type} #{d.display_text} hi at #{p.x.to_i},#{p.y.to_i}"
              request_rebuild
              nil
            }) { text("zone") }
          end
          text(@dropped, id: "dropped")
        end
      end
    end
  end

  # An image by its source (a key and the bytes the program carries, as `embed_image` makes one) and by its path; a
  # click makes the first larger
  class Images < CrymbleUI::App
    LOGO = CrymbleUI::ImageSource.new("logo.png", File.read("#{__DIR__}/../../../rust/ports/src/assets/tutorials/crystal_logo.png").to_slice)
    property big = false

    def build : CrymbleUI::Widget
      window("Images", 240, 160) do
        hstack(spacing: 6, padding: 6) do
          image(LOGO, id: "logo", width: @big ? 64.0 : 32.0, height: 32.0, tint: Color.new(255, 100, 100, 128))
          image("by/path.png", id: "path", width: 16.0, height: 16.0)
          button("Grow", id: "grow") do
            @big = !@big
            request_rebuild
          end
        end
      end
    end
  end

  # Container subclasses of each composable builder (decorated aside), each with its build; a click retitles the card
  class Card < CrymbleUI::VStack
    def initialize(@title : String)
      super(spacing: 5.0, padding: 10.0, background_color: Color.new(60, 60, 80))
    end

    def build
      text(@title, font_scale: 1, color: Color.new(255, 220, 100))
    end
  end

  class Row < CrymbleUI::HStack
    def initialize(@n : Int32)
      super(spacing: 4.0)
    end

    def build
      @n.times { |i| text("r#{i}") }
    end
  end

  class Flowing < CrymbleUI::FlowLayout
    def initialize(@n : Int32)
      super(hspacing: 6.0)
    end

    def build
      @n.times { |i| text("f#{i}") }
    end
  end

  class Tabbed < CrymbleUI::Tabs
    def initialize(active : Int32)
      super(active: active)
    end

    def build
      tab("one") { text("page one") }
      tab("two") { text("page two") }
    end
  end

  class Composed < CrymbleUI::App
    property clicks = 0

    def build : CrymbleUI::Widget
      window("Composed", 320, 240) do
        vstack(spacing: 6, padding: 6) do
          widget Card.new("Card #{@clicks}")
          widget Row.new(@clicks + 1)
          widget Flowing.new(3)
          widget Tabbed.new(1)
          button("Retitle", id: "retitle") do
            @clicks += 1
            request_rebuild
          end
        end
      end
    end
  end

  # rust/crymbleui/src/tests/crosscheck.rs's `Binds`: Sources the app keeps
  class Binds < CrymbleUI::App
    @name = Source(String).new("")
    @on = Source(Bool).new(false)
    @pick = Source(Int32).new(0)
    @shows = 0

    def build : CrymbleUI::Widget
      window("Binds", 320, 220) do
        vstack(id: "main", spacing: 4, padding: 4) do
          text_input(bind: @name, id: "entry", placeholder: "type")
          checkbox("On", bind: @on, id: "on")
          combo_box(["x", "y", "z"], bind: @pick, id: "pick", width: 100)
          text("#{@name.get} #{@on.get} #{@pick.get} #{@shows}", id: "shown")
          button("Show", id: "show") { @shows += 1; request_rebuild }
        end
      end
    end
  end
end
