require "./spec_helper"

private alias Driver = CrymbleUI::Testing::Driver

# ---- the derivation of the composable builders, over an owner of the spec's own ----

# A container whose constructor names its spacing `gap`
class SpecBox < CrymbleUI::VStack
  def initialize(id : String? = nil, gap : Float64 = 2.0)
    super(id: id, spacing: gap)
  end
end

# A container whose class answers a label (as crymbleui's Button and Image do): a Crystal subclass is named by it
class SpecLabelled < CrymbleUI::VStack
  def label : String?
    "lab"
  end
end

# A container whose constructor takes a `label` of its own (not crymbleui's `label`)
class SpecCaptioned < CrymbleUI::VStack
  getter caption : String

  def initialize(id : String? = nil, label : String = "")
    @caption = label
    super(id: id)
  end
end

# A container made by its own `self.new` (which counts what it makes): a Crystal subclass is made by it too
class SpecCounted < CrymbleUI::VStack
  class_property made = 0

  def self.new(id : String? = nil)
    SpecCounted.made += 1
    instance = allocate
    instance.initialize(id: id)
    instance
  end
end

# A container with a parameter named as the twin's first
class SpecTagged < CrymbleUI::VStack
  def initialize(named : String = "")
    super(id: named)
  end
end

# Builders of every shape the derivation tells apart (read by macro; only the twins of the composable ones are called)
# Another class of that short name, in another namespace
module SpecElsewhere
  class SpecBox < CrymbleUI::HStack
    def initialize(id : String? = nil)
      super(id: id)
    end
  end
end

module SpecOwner
  GAP = 3.0

  # composable: its parameters (a name of its own, a default of its own) are the twin's
  def box(id : String? = nil, gap : Float64 = 2.0, &block) : SpecBox
    b = SpecBox.new(id: id, gap: gap)
    attach(b)
    with_container(b, &block)
    b
  end

  # another shape (the container added another way): not composable
  def bent(id : String? = nil, &block) : CrymbleUI::VStack
    s = CrymbleUI::VStack.new(id: id)
    current_container.add_child(s)
    with_container(s, &block)
    s
  end

  # a parameter its constructor does not take by its own name: not composable
  def partial(id : String? = nil, spacing : Float64 = 1.0, &block) : CrymbleUI::VStack
    s = CrymbleUI::VStack.new(id: id)
    attach(s)
    with_container(s, &block)
    s
  end

  # no block: no container
  def leaf(id : String? = nil) : CrymbleUI::VStack
    s = CrymbleUI::VStack.new(id: id)
    attach(s)
    s
  end

  # composable: no parameter besides its block
  def bare(&block) : CrymbleUI::VStack
    s = CrymbleUI::VStack.new
    attach(s)
    with_container(s, &block)
    s
  end

  # composable: its constructor takes a `label` of its own
  def captioned(id : String? = nil, label : String = "", &block) : SpecCaptioned
    c = SpecCaptioned.new(id: id, label: label)
    attach(c)
    with_container(c, &block)
    c
  end

  # composable: a default that names the owner's constant
  def gapped(id : String? = nil, gap : Float64 = GAP, &block) : SpecBox
    b = SpecBox.new(id: id, gap: gap)
    attach(b)
    with_container(b, &block)
    b
  end

  # composable: its class answers a label
  def labelled(id : String? = nil, &block) : SpecLabelled
    l = SpecLabelled.new(id: id)
    attach(l)
    with_container(l, &block)
    l
  end

  # composable: its class is made by its own `self.new`
  def counted(id : String? = nil, &block) : SpecCounted
    c = SpecCounted.new(id: id)
    attach(c)
    with_container(c, &block)
    c
  end

  # composable: its block named otherwise
  def wrapped(id : String? = nil, &content) : SpecBox
    b = SpecBox.new(id: id)
    attach(b)
    with_container(b, &content)
    b
  end

  # a positional argument to its constructor: not composable
  def positional(id : String? = nil, &block) : SpecBox
    b = SpecBox.new(id, gap: 1.0)
    attach(b)
    with_container(b, &block)
    b
  end

  # attached by another receiver-less call: not composable
  def registered(id : String? = nil, &block) : SpecBox
    b = SpecBox.new(id: id)
    register(b)
    with_container(b, &block)
    b
  end

  # a parameter named as the twin's first: not composable
  def tagged(named : String = "", &block) : SpecTagged
    t = SpecTagged.new(named: named)
    attach(t)
    with_container(t, &block)
    t
  end

  # a splat: not composable
  def splatted(*ids : String, &block) : SpecBox
    b = SpecBox.new
    attach(b)
    with_container(b, &block)
    b
  end

  # another body: not composable
  def longer(id : String? = nil, &block) : SpecBox
    b = SpecBox.new(id: id)
    attach(b)
    with_container(b, &block)
    b.spacing = 1.0
    b
  end

  # another value answered: not composable
  def answering(id : String? = nil, &block) : SpecBox?
    b = SpecBox.new(id: id)
    attach(b)
    with_container(b, &block)
    nil
  end

  # a statement (declared `: Nil`): it places no widget, whatever its body - not composable
  def stated(id : String? = nil, &block) : Nil
    b = SpecBox.new(id: id)
    attach(b)
    with_container(b, &block)
    b
  end

  # its block named as the twin's first parameter: not composable
  def blocknamed(id : String? = nil, &named) : SpecBox
    b = SpecBox.new(id: id)
    attach(b)
    with_container(b, &named)
    b
  end

  # the composable shape, but its class's short name is SpecBox's, composed already: not composable
  def elsewhere(id : String? = nil, &block) : SpecElsewhere::SpecBox
    b = SpecElsewhere::SpecBox.new(id: id)
    attach(b)
    with_container(b, &block)
    b
  end

  # a private def is no builder: no line
  private def hidden(id : String? = nil, &block) : SpecBox
    b = SpecBox.new(id: id)
    attach(b)
    with_container(b, &block)
    b
  end
end

module SpecComposed
  include CrymbleUI
  CrymbleUIHost.composites_of(::SpecOwner)

  # an app placing the twin, as the replay does
  class App1 < CrymbleUI::App
    include Composites

    def build : CrymbleUI::Widget
      window("t", 100, 100) do
        vstack do
          box("Boxed") { text("in it") }
          box("Spaced", gap: 7.0) { }
        end
      end
    end
  end

  # an app placing a twin of every other composable shape
  class App2 < CrymbleUI::App
    include Composites

    def build : CrymbleUI::Widget
      window("t", 100, 100) do
        vstack do
          bare("Bare") { text("b") }
          captioned("Cap", label: "cap") { }
          gapped("Gap") { }
          labelled("Named") { text("in") }
          counted("Counted") { }
          wrapped("Wrapped") { text("w") }
        end
      end
    end
  end

  # Crystal's subclasses of the same bases, as an app writes them
  class SubLabelled < SpecLabelled
    def build
      text("in")
    end
  end

  class SubCounted < SpecCounted
  end

  class App3 < CrymbleUI::App
    def build : CrymbleUI::Widget
      window("t", 100, 100) do
        vstack do
          widget SubLabelled.new
          widget SubCounted.new
        end
      end
    end
  end
end

# The twins' signatures, as text
private SPEC_TWINS = {{ SpecComposed::Composites.methods.map { |m| "#{m.name}(#{m.args.map(&.stringify).join(", ").id}, &#{m.block_arg}) : #{m.return_type}" } }}

# The dump's lines of one op: its head and its argument lines
private def lines_of(set : String, name : String) : Array(String)
  out = [] of String
  on = false
  CrymbleUIHost::Vocabulary.dump.each_line do |l|
    if l.starts_with?("call ") || l.starts_with?("skip ") || !l.starts_with?(' ')
      w = l.split(' ')
      on = w[0] == "call" && w[1] == set && w[3] == name
      out << l if on
    elsif on
      out << l
    end
  end
  out
end

describe "the composable builders" do
  it "are those of the composable shape, each twin taking the builder's parameters after `named`" do
    SPEC_TWINS.should eq [
      "box(named : String, id : String | ::Nil = nil, gap : Float64 = 2.0, &block) : ComposedSpecBox",
      "bare(named : String, &block) : ComposedVStack",
      "captioned(named : String, id : String | ::Nil = nil, label : String = \"\", &block) : ComposedSpecCaptioned",
      "gapped(named : String, id : String | ::Nil = nil, gap : Float64 = GAP, &block) : ComposedSpecBox",
      "labelled(named : String, id : String | ::Nil = nil, &block) : ComposedSpecLabelled",
      "counted(named : String, id : String | ::Nil = nil, &block) : ComposedSpecCounted",
      "wrapped(named : String, id : String | ::Nil = nil, &content) : ComposedSpecBox",
    ]
  end

  it "record why each other block builder is not, at the first part of the shape it fails" do
    SpecComposed::Composites::NOT_COMPOSABLE.should eq [
      {"bent", "attaches by `current_container.add_child(s)`, not `attach(s)`"},
      {"partial", "does not pass `spacing` to CrymbleUI::VStack.new"},
      {"positional", "passes a positional argument to SpecBox.new"},
      {"registered", "attaches by `register(b)`, not `attach(b)`"},
      {"tagged", "has a parameter `named`: the twin's first is the composite's name"},
      {"splatted", "takes a splat: the twin passes each parameter by its name"},
      {"longer", "is 5 expressions, not the 4 of `x = X.new(..); attach(x); with_container(x, &block); x`"},
      {"answering", "answers `nil`, not `b`"},
      {"stated", "is a statement (declared : Nil): it places no widget"},
      {"blocknamed", "has a parameter `named`: the twin's first is the composite's name"},
      {"elsewhere", "makes SpecElsewhere::SpecBox, whose short name is that of SpecBox, composed already: one class ComposedSpecBox"},
    ]
  end

  it "and the ones not composable are every block builder of crymbleui's, each once, a `skip compose` line with why" do
    block_builders = {{ CrymbleUI::DSL::BuilderMethods.methods.select { |m| m.visibility == :public && (m.block_arg || m.accepts_block?) }.map(&.name.stringify) }}
    lines = CrymbleUIHost::Vocabulary.dump.lines
    composed = lines.select(&.starts_with?("call compose ")).map(&.split(' ')[3]) - ["decorated"]
    skipped = lines.select(&.starts_with?("skip compose ")).map(&.split(' ')[2])
    (composed + skipped).sort.should eq block_builders.sort
    skipped.size.should be > 20
    (skipped & composed).should be_empty
    lines.should contain "skip compose expanded attaches by `current_container.add_child(exp)`, not `attach(exp)`"
    lines.select(&.starts_with?("skip compose ")).each { |l| l.split(' ').size.should be > 4 }
  end

  it "of the other shapes make a widget of the builder's class, made and named as a Crystal subclass is" do
    SpecCounted.made = 0
    root = SpecComposed::App2.new.build
    paths = root.find_all { |_w| true }.map(&.path_id)
    paths.should eq ["Window", "Window/VStack", "Window/VStack/Bare", "Window/VStack/Bare/b", "Window/VStack/Cap",
                     "Window/VStack/Gap", "Window/VStack/lab", "Window/VStack/lab/in", "Window/VStack/Counted",
                     "Window/VStack/Wrapped", "Window/VStack/Wrapped/w"]
    root.find_all(&.is_a?(SpecCaptioned)).map(&.as(SpecCaptioned).caption).should eq ["cap"]
    root.find_all(&.is_a?(SpecComposed::ComposedSpecBox)).map(&.as(SpecBox).spacing).should eq [3.0, 2.0]
    SpecCounted.made.should eq 1
    # Crystal's own subclasses: named by the base's label, made by the base's `self.new`
    crystal = SpecComposed::App3.new.build
    crystal.find_all { |_w| true }.map(&.path_id).should contain "Window/VStack/lab"
    SpecCounted.made.should eq 2
  end

  it "make a widget of the builder's class, named by the composite, with the builder's arguments" do
    root = SpecComposed::App1.new.build
    boxed = root.find_all { |w| w.is_a?(SpecComposed::ComposedSpecBox) }
    boxed.map(&.path_id).should eq ["Window/VStack/Boxed", "Window/VStack/Spaced"]
    boxed.map(&.as(SpecBox).spacing).should eq [2.0, 7.0]
    boxed.first.children.map(&.path_id).should eq ["Window/VStack/Boxed/in it"]
  end

  it "are vstack, hstack, flow and tabs in crymbleui, and decorated; each twin is its builder's line after `named`" do
    composed = CrymbleUIHost::Vocabulary.dump.lines.select(&.starts_with?("call compose ")).map(&.split(' ')[3])
    composed.sort.should eq ["decorated", "flow", "hstack", "tabs", "vstack"]
    %w(vstack hstack flow tabs).each do |name|
      el = lines_of("element", name)
      co = lines_of("compose", name)
      co[1].should eq "  arg named str req"
      co[2..].should eq el[1..]
      co[0].split(' ')[4].should eq el[0].split(' ')[4] # the block: children
      co[0].split(' ')[5].should eq "Composed" + el[0].split(' ')[5]
    end
    lines_of("compose", "decorated")[1..3].should eq ["  arg named str req", "  arg decoration decoration req", "  arg id opt:str opt nil"]
    CrymbleUIHost::Vocabulary.dump.lines.should contain "class ComposedVStack VStack"
    CrymbleUIHost::Vocabulary.dump.lines.should contain "class ForeignDecorated DecoratedContainer"
  end
end

# ---- composites against Crystal's own subclasses ----

module CompTwins
  include CrymbleUI

  class Card < CrymbleUI::VStack
    def initialize(@input : String, id : String? = nil)
      super(id: id, spacing: 5.0)
    end

    def build
      text("card")
      text_input(id: @input)
    end
  end

  # another class of the same base
  class Other < CrymbleUI::VStack
    def initialize(@input : String)
      super(spacing: 5.0)
    end

    def build
      text("card")
      text_input(id: @input)
    end
  end

  class Row < CrymbleUI::HStack
    def initialize
      super(spacing: 4.0)
    end

    def build
      text("r")
    end
  end

  class Flowing < CrymbleUI::FlowLayout
    def initialize
      super(hspacing: 8.0, vspacing: 4.0)
    end

    def build
      text("f")
    end
  end

  class Tabbed < CrymbleUI::Tabs
    def initialize
      super()
    end

    def build
      tab("one") { text("t1") }
      tab("two") { text("t2") }
    end
  end

  class Decor < CrymbleUI::DecoratedContainer
    def initialize
      super(padding: 6.0, spacing: 2.0)
    end

    def draw_background(bounds : Rect) : Array(DrawPrimitive)
      primitives { fill_rect(Rect.new(0, 0, bounds.width, bounds.height), Color.new(200, 40, 40, 255)) }
    end

    def draw_foreground(bounds : Rect) : Array(DrawPrimitive)
      primitives { draw_rect(Rect.new(0, 0, bounds.width, bounds.height), Color.new(250, 220, 0, 255), 2.0) }
    end

    def build
      text("decorated")
    end
  end

  # What a build shows: one of the layouts of `Layout`
  class LayoutState
    property layout = :card
  end

  class App1 < CrymbleUI::App
    getter state = LayoutState.new

    def build : CrymbleUI::Widget
      window("c", 300, 300) do
        vstack(id: "v") do
          case @state.layout
          when :card    then widget Card.new("in")
          when :other   then widget Other.new("in")
          when :plain   then vstack(spacing: 5.0) { text("card"); text_input(id: "in") }
          when :two     then widget(Card.new("in1", "c1")); widget(Card.new("in2", "c2"))
          when :swapped then widget(Card.new("in2", "c2")); widget(Card.new("in1", "c1"))
          when :decor then widget Decor.new
          when :tabs  then widget Tabbed.new
          when :all
            widget Card.new("in")
            widget Row.new
            widget Flowing.new
            widget Tabbed.new
            widget Decor.new
          end
        end
      end
    end
  end
end

# The foreign side's build of the same layouts: each Crystal class a composite named as it
private def card(ui : Enc::Ui, named : String, input : String, id : String? = nil) : Nil
  args = {"named" => named, "spacing" => 5.0} of String => Enc::V
  args["id"] = id if id
  ui.compose("vstack", args) do
    ui.el("text", {"content" => "card"} of String => Enc::V)
    ui.el("text_input", {"id" => input} of String => Enc::V)
  end
end

# The decoration's paint: kind 1 its background, kind 2 its foreground (as the Rust side registers a decoration's two;
# the kinds a foreign side numbers densely)
class DecorForeign < CrymbleUIHost::Foreign
  property swapped = false
  getter inner : Enc::Foreign(CompTwins::LayoutState)

  def initialize(@inner)
  end

  def state : CompTwins::LayoutState
    @inner.state
  end

  def build_bytes : Bytes
    @inner.build_bytes
  end

  # the gauge's kind 0 (its inner side's), the decoration's two
  def kinds : UInt32
    3_u32
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    @inner.event(slot, payload)
  end

  def paint(kind : UInt32, data : Bytes, b : CrymbleUI::Rect, & : Bytes -> Array(CrymbleUI::DrawPrimitive)) : Array(CrymbleUI::DrawPrimitive)
    data.should eq Bytes[1, 2]
    ui = Enc::Ui.new
    if (kind == 1) != @swapped
      a = {"bounds" => [0.0, 0.0, b.width, b.height] of Enc::V, "color" => [200, 40, 40, 255] of Enc::V} of String => Enc::V
      ui.write(ui.pick("fill_rect", a, nil, false, "paint"), a, nil, nil) { }
    else
      a = {"bounds" => [0.0, 0.0, b.width, b.height] of Enc::V, "color" => [250, 220, 0, 255] of Enc::V, "width" => 2.0} of String => Enc::V
      ui.write(ui.pick("draw_rect", a, nil, false, "paint"), a, nil, nil) { }
    end
    yield ui.bytes.dup
  end
end

private def composed_build(ui : Enc::Ui, s : CompTwins::LayoutState) : Nil
  ui.el("window", {"title" => "c", "width" => 300, "height" => 300} of String => Enc::V) do
    ui.el("vstack", {"id" => "v"} of String => Enc::V) do
      case s.layout
      when :card  then card(ui, "Card", "in")
      when :other then card(ui, "Other", "in")
      when :plain
        ui.el("vstack", {"spacing" => 5.0} of String => Enc::V) do
          ui.el("text", {"content" => "card"} of String => Enc::V)
          ui.el("text_input", {"id" => "in"} of String => Enc::V)
        end
      when :two
        card(ui, "Card", "in1", "c1")
        card(ui, "Card", "in2", "c2")
      when :swapped
        card(ui, "Card", "in2", "c2")
        card(ui, "Card", "in1", "c1")
      when :decor
        ui.compose("decorated", {"named" => "Decor", "decoration" => [1, Bytes[1, 2]] of Enc::V,
                                 "padding" => 6.0, "spacing" => 2.0} of String => Enc::V) do
          ui.el("text", {"content" => "decorated"} of String => Enc::V)
        end
      when :tabs
        ui.compose("tabs", {"named" => "Tabbed"} of String => Enc::V) do
          ui.el("tab", {"text" => "one"} of String => Enc::V) { ui.el("text", {"content" => "t1"} of String => Enc::V) }
          ui.el("tab", {"text" => "two"} of String => Enc::V) { ui.el("text", {"content" => "t2"} of String => Enc::V) }
        end
      when :all
        card(ui, "Card", "in")
        ui.compose("hstack", {"named" => "Row", "spacing" => 4.0} of String => Enc::V) { ui.el("text", {"content" => "r"} of String => Enc::V) }
        ui.compose("flow", {"named" => "Flowing"} of String => Enc::V) { ui.el("text", {"content" => "f"} of String => Enc::V) }
        ui.compose("tabs", {"named" => "Tabbed"} of String => Enc::V) do
          ui.el("tab", {"text" => "one"} of String => Enc::V) { ui.el("text", {"content" => "t1"} of String => Enc::V) }
          ui.el("tab", {"text" => "two"} of String => Enc::V) { ui.el("text", {"content" => "t2"} of String => Enc::V) }
        end
        ui.compose("decorated", {"named" => "Decor", "decoration" => [1, Bytes[1, 2]] of Enc::V,
                                 "padding" => 6.0, "spacing" => 2.0} of String => Enc::V) do
          ui.el("text", {"content" => "decorated"} of String => Enc::V)
        end
      end
    end
  end
end

# Both apps, the Crystal one and the composites', in a driver each
private def both(layout = :card, swapped = false) : {CompTwins::App1, Driver, CrymbleUIHost::GenApp, DecorForeign, Driver}
  crystal = CompTwins::App1.new
  crystal.state.layout = layout
  f = DecorForeign.new(Enc::Foreign(CompTwins::LayoutState).new(CompTwins::LayoutState.new) { |ui, s| composed_build(ui, s) })
  f.state.layout = layout
  f.swapped = swapped
  composed = CrymbleUIHost::GenApp.new(f)
  {crystal, Driver.new(crystal, 300, 300), composed, f, Driver.new(composed, 300, 300)}
end

private def paths(d : Driver) : Array(String)
  d.find("v").find_all { |_w| true }.map(&.path_id)
end

# Type into `input`, then rebuild with `layout` - the Crystal app, then the composites' (one after the other: focus is
# crymbleui's one focus manager): what the input `read` then holds and which widget has the focus, in each
private def after_rebuild(from, to, input = "in", read = "in") : {String?, String?, String?, String?}
  crystal, cd, composed, f, fd = both(from)
  cd.type(input, "Zed")
  crystal.state.layout = to
  crystal.request_rebuild
  cd.settle
  first = {cd.present?(read) ? cd.text(read) : nil, cd.focused_id}
  CrymbleUI::Widget.focus_manager.clear_focus
  fd.type(input, "Zed")
  f.state.layout = to
  composed.request_rebuild
  fd.settle
  {first[0], first[1], fd.present?(read) ? fd.text(read) : nil, fd.focused_id}
end

describe "a composite" do
  it "is named in the tree as the Crystal subclass it stands for, at every composable builder and decorated" do
    _, cd, _, _, fd = both(:all)
    paths(fd).should eq paths(cd)
    paths(fd).should contain "Window/v/Card"
    paths(fd).should contain "Window/v/Tabbed/TabPage/t1"
    paths(fd).should contain "Window/v/Decor/decorated"
  end

  it "paints a decoration's background under its children and its foreground over them, as DecoratedContainer's" do
    # each app's pixels read before the next app's driver is made (headless renderers share crymbleui's registries)
    crystal = Arms.pixels(both(:all)[1])
    Arms.pixels(both(:all)[4]).should eq crystal
    Arms.pixels(both(:all, swapped: true)[4]).should_not eq crystal
  end

  it "kept across a rebuild keeps the focus inside it, as a Crystal subclass does" do
    r = after_rebuild(:card, :card)
    r[1].should eq "in"
    {r[2], r[3]}.should eq({r[0], r[1]})
  end

  it "replaced by the plain container starts fresh, as a Crystal subclass replaced by its base does" do
    r = after_rebuild(:card, :plain)
    r[1].should be_nil
    {r[2], r[3]}.should eq({r[0], r[1]})
  end

  it "reordered by id keeps each one's own state, as Crystal's" do
    r = after_rebuild(:two, :swapped, "in1", "in1")
    r[1].should eq "in1"
    {r[2], r[3]}.should eq({r[0], r[1]})
  end

  # THE STATED LIMIT (owner-accepted): two composite TYPES of one builder are one host class, so at one id-less
  # position across a rebuild they PAIR (their children too: the input keeps the edit and the focus), where Crystal's
  # two classes start fresh. This spec says what happens; a change either way fails it.
  it "of another type of the same builder at one position PAIRS with the old one, where Crystal starts fresh" do
    _, crystal_focus, _, focus = after_rebuild(:card, :other)
    crystal_focus.should be_nil
    focus.should eq "in"
  end
end


