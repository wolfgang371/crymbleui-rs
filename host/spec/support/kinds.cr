# A vocabulary of the spec's own, derived by the same macro over owners that name every wire kind:
# scalars, an enum with gaps, a @[Flags] enum, value structs (crymbleui's and one of the spec's, with a default and a
# constant), nilables, Arrays (of scalars, structs, Arrays), Time::Span, Proc-typed arguments, typed and untyped
# blocks, a block returning rows, a default naming an earlier parameter. Each builder records what it was called
# with, so a spec reads exactly what a replay passed.
module KindsSpec
  include CrymbleUI
  include CrymbleUIHost # its derive macro, expanded here: the owners' restrictions resolve in this namespace

  enum Mode
    A =  3
    B =  7
    C = -2
  end

  @[Flags]
  enum Edge
    Top
    Left
    Bottom
  end

  struct Pt
    getter x : Int32
    getter label : String
    getter on : Bool

    def initialize(@x : Int32, @label : String, @on : Bool = true)
    end

    def initialize(other : Float64) # not a wire constructor: its parameter is no getter
      @x = other.to_i
      @label = ""
      @on = false
    end

    def self.origin : Pt
      Pt.new(0, "o")
    end

    def moved(by : Int32 = 1) : Pt
      Pt.new(x + by, label, on)
    end
  end

  # THE WIRE CONSTRUCTOR's cases (docs/dump_format.md, "The wire constructor"), each named by a query of `Ask` below.
  # A key and bytes, the bytes optional (crymbleui's ImageSource has this shape)
  struct Blob
    getter key : String
    getter bytes : Bytes?

    def initialize(@key : String, @bytes : Bytes? = nil)
    end
  end

  # Fields that are no scalars - a struct named nowhere else (derived first: Outer waits for it), an enum, a nilable
  # struct - beside a constructor of a parameter without a getter
  struct Outer
    getter inner : Inner
    getter mode : Mode
    getter tint : Color?

    def initialize(@inner : Inner, @mode : Mode, @tint : Color? = nil)
    end

    def initialize(seed : Int32)
      @inner = Inner.new(seed)
      @mode = Mode::A
      @tint = nil
    end
  end

  struct Inner
    getter n : Int32

    def initialize(@n : Int32)
    end
  end

  # The tie-break: two constructors are wire constructors (Color is derived before this struct is met); the one whose
  # parameters are all scalar fields wins
  struct Tied
    getter a : Int32
    getter b : Int32
    getter color : Color

    def initialize(@a : Int32, @b : Int32)
      @color = Color.new(a.to_u8!, b.to_u8!, 0)
    end

    def initialize(@color : Color)
      @a = @b = color.r.to_i
    end
  end

  # Two constructors of scalar fields: no tie-break chooses, no kind
  struct Twice
    getter a : Int32
    getter b : Int32

    def initialize(@a : Int32)
      @b = 0
    end

    def initialize(@b : Int32, @a : Int32)
    end
  end

  # No wire constructor: an optional parameter WITH a getter of its name of another type is neither a field nor
  # omitted; a constructor of omitted parameters alone has no field
  struct Shadow
    getter n : Int32
    getter label : String

    def initialize(@n : Int32, label : Symbol = :x)
      @label = label.to_s
    end

    def initialize(extra : Hash(String, Int32) = {} of String => Int32)
      @n = extra.size
      @label = ""
    end
  end

  # An omitted parameter (optional, no getter): its default applies when it is built from the wire, so it crosses
  # toward the foreign side only - what the parameter holds would be lost on the way back (crymbleui's ThemeData has
  # this shape: its `all_colors`)
  struct Partial
    getter n : Int32
    getter extra : Int32
    getter last : Int32

    # a field after the omitted parameter: built by name, `last` is not `more`
    def initialize(@n : Int32, more : Hash(String, Int32) = {"x" => 1}, @last : Int32 = 9)
      @extra = more.size
    end

    def doubled : Int32
      n * 2
    end
  end

  # A field of such a struct: this one crosses toward the foreign side only too
  struct Holder
    getter part : Partial

    def initialize(@part : Partial)
    end
  end

  # Defaults: a literal's is written (nil, a number); a struct's, an enum's or bytes' has no literal on the foreign
  # side - not written, the field is an argument there; so is a constant of such fields
  struct Defaults
    getter n : Int32
    getter inner : Color
    getter mode : Mode
    getter raw : Bytes
    getter tint : Color?
    getter scale : Float64

    def initialize(@n : Int32, @inner : Color = Color.new(1, 2, 3, 4), @mode : Mode = Mode::B, @raw : Bytes = Bytes[9],
                   @tint : Color? = nil, @scale : Float64 = 1.5)
    end

    def self.unit : Defaults
      Defaults.new(1)
    end
  end

  # Two structs whose getters name each other: neither is read before the other, so neither crosses, and each says
  # why; the derivation goes on (it waited for the other forever)
  struct CycleA
    getter x : Int32

    def initialize(@x : Int32, b : CycleB? = nil)
    end

    def b : CycleB?
      nil
    end
  end

  struct CycleB
    getter y : Int32

    def initialize(@y : Int32, a : CycleA? = nil)
    end

    def a : CycleA?
      nil
    end
  end

  # A cycle of three (each member names the whole cycle, from itself), a struct with a field of its own type, and one
  # that only names a member of a cycle (its field has no kind, and it says why)
  struct Ring1
    getter x : Int32

    def initialize(@x : Int32, r : Ring2? = nil)
    end

    def r : Ring2?
      nil
    end
  end

  struct Ring2
    getter x : Int32

    def initialize(@x : Int32, r : Ring3? = nil)
    end

    def r : Ring3?
      nil
    end
  end

  struct Ring3
    getter x : Int32

    def initialize(@x : Int32, r : Ring1? = nil)
    end

    def r : Ring1?
      nil
    end
  end

  struct Selfish
    getter x : Int32

    def initialize(@x : Int32, s : Selfish? = nil)
    end

    def s : Selfish?
      nil
    end
  end

  struct Referrer
    getter n : Int32
    getter c : CycleA

    def initialize(@n : Int32, @c : CycleA)
    end
  end

  # Values the foreign side's literal reader does not take: a string default (the field is an argument there, so it is
  # not written: `"a b"` would split the line), a constant with a string or a nilable field (not listed)
  struct Worded
    getter n : Int32
    getter label : String

    def initialize(@n : Int32 = 2, @label : String = "a b")
    end

    def self.blank : Worded
      Worded.new(0, "")
    end
  end

  struct Maybe
    getter n : Int32
    getter m : Int32?

    def initialize(@n : Int32, @m : Int32? = nil)
    end

    def self.none : Maybe
      Maybe.new(0, nil)
    end
  end

  # a module of setters a class includes: its public setters are the class's properties
  module Dims
    @dim = 0

    def dim=(@dim : Int32) : Nil
    end

    def dim : Int32
      @dim
    end
  end

  # A widget class of the spec's own, placed by `lamp`: its setters are properties a handle writes and reads (derived,
  # as crymbleui's are): `glow` with its getter, `hue` without one, `on_glow` a Proc (no property), `tint` with a getter
  # of another type, `lit?` the getter of `lit=`, `dim` its module's, `shade=` two setters (no property), `ray` whose
  # getter a subclass makes private (no getter), `beam=` of a type nested in the class (no property)
  class Lamp < CrymbleUI::Text
    include Dims
    enum Level
      Low
      High
    end

    property ray : Int32 = 0
    property glow : Int32 = 0
    @hue = 0.0
    property on_glow : Proc(Nil)? = nil
    @tint : Color? = nil
    property? lit : Bool = false

    def hue=(@hue : Float64) : Nil
    end

    def tint=(@tint : Color?) : Nil
    end

    def tint : Color
      @tint || Color.new(0, 0, 0)
    end

    # an overload: no property (which would `set_shade` write?), named in the dump
    def shade=(v : Int32) : Nil
    end

    def shade=(v : String) : Nil
    end

    def beam=(v : Level) : Nil
    end

    # a struct crossing toward the foreign side only: no property
    def part=(v : Partial) : Nil
    end
  end

  # A subclass that overrides `glow=` with its own type (its getter stays Lamp's) and adds a `hue=` of another type
  # than Lamp's (Crystal keeps both: no property on this class, Lamp's stays); `ray=` overridden and its getter made
  # private (`ray` cannot be called from outside on this class, nor on a Lamp), a `beam=` beside Lamp's of a type
  # nested there
  class BrightLamp < Lamp
    def glow=(value : Int32)
      super(value * 2)
    end

    def hue=(v : String) : Nil
    end

    def ray=(value : Int32)
      super
    end

    private def ray : Int32
      0
    end

    def beam=(v : Int32) : Nil
    end
  end

  class_property log = [] of String
  class_property block : Proc(Int32, String, Nil)? = nil
  class_property proc : Proc(String, Mode, Nil)? = nil
  class_property stash : Proc(Nil)? = nil

  module Owner
    def every(s : String, i : Int32, u : UInt8, f : Float64, b : Bool, e : Mode, fl : Edge, c : Color, p : Pt,
              sp : Time::Span, as_ : Array(String), ap : Array(Pt), aa : Array(Array(Int32)),
              os : String? = nil, oi : Int32 = 7, oe : Mode = Mode::B, oc : Color? = Color.new(1, 2, 3),
              oarr : Array(Float64)? = nil, ofl : Edge = Edge::Left, osp : Time::Span = 2.seconds, of : Float64 = 1,
              dep : Int32 = i + 1, ou : UInt8 = 9_u8, op : Pt = Pt.origin, &block : Int32, String -> Nil) : Text
      KindsSpec.log << {s, i, u, f, b, e, fl, c, p, sp, as_, ap, aa}.inspect
      KindsSpec.log << {os, oi, oe, oc, oarr, ofl, osp, of, dep, ou, op}.inspect
      KindsSpec.block = block
      text("every")
    end

    # the root: a window around the rest
    def frame(&block) : Window
      window("k", 300, 200, &block)
    end

    def cell(label : String) : Text
      text(label)
    end

    def lamp(label : String, id : String? = nil) : Lamp
      w = Lamp.new(label, id: id)
      widget(w)
      w
    end

    def bright_lamp(label : String) : BrightLamp
      w = BrightLamp.new(label)
      widget(w)
      w
    end

    # an untyped block: children
    def holder(id : String? = nil, tag : Mode? = nil, &block) : VStack
      KindsSpec.log << {:holder, id, tag}.inspect
      vstack(id: id, &block)
    end

    # a block returning the rows of widgets it builds
    def rows(spacing : Float64 = 0.0, &block : -> Array(Array(Widget))) : RecursiveGrid
      recursive_grid(spacing: spacing, &block)
    end

    # an optional Proc-typed argument, given or not
    def with_proc(label : String, on_change : Proc(String, Mode, Nil)? = nil) : Text
      KindsSpec.proc = on_change
      KindsSpec.log << {:with_proc, label, !on_change.nil?}.inspect
      text(label)
    end

    # an optional argument without a kind: offered without it
    def omitting(n : Int32 = 1, h : Hash(String, String)? = nil) : Text
      KindsSpec.log << {:omitting, n, h}.inspect
      text("omitting")
    end

    # a required argument without a kind: skipped
    def needs_hash(h : Hash(String, String)) : Text
      text("never")
    end

    def no_return_type(n : Int32)
      text("never")
    end

    def not_a_widget(n : Int32) : Int32
      n
    end

    # a block whose value would cross toward crymbleui: a struct that crosses toward the foreign side only cannot
    def partial_block(&block : -> Partial) : Text
      text(block.call.n.to_s)
    end

    # a builder whose required argument crosses toward the foreign side only: skipped, naming why; optional: omitted
    def partial_frame(p : Partial, &block) : VStack
      vstack(&block)
    end

    def partial_opt(n : Int32 = 0, p : Partial? = nil) : Text
      text(n.to_s)
    end

    # a block whose value is a widget (`ret:el`), in the shape of a composable container builder (`x = X.new(..);
    # attach(x); with_container(x, &block); x`): the one-widget rule and the composable rule read the same def
    def boxed(id : String? = nil, &block : -> Widget) : VStack
      x = VStack.new(id: id)
      attach(x)
      with_container(x, &block)
      x
    end

    # a statement whose block crymbleui keeps where the host does not look (a class property, no field of the App)
    def on_stash(&block : -> Nil) : Nil
      KindsSpec.stash = block
    end

    # statements the foreign side cannot write, each skipped by name: without a block, with an optional argument,
    # overloaded
    def note(text : String) : Nil
      KindsSpec.log << text
    end

    def on_tick(every : Int32 = 1, &block : -> Nil) : Nil
      KindsSpec.stash = block
    end

    def on_mark(&block : -> Nil) : Nil
      KindsSpec.stash = block
    end

    def on_mark(tag : String, &block : -> Nil) : Nil
      KindsSpec.stash = block
    end
  end

  module Nothing
  end

  module Ask
    def echo(p : Pt, modes : Array(Mode), sp : Time::Span? = nil) : Array(Pt)?
      return nil if modes.empty?
      modes.map { |m| Pt.new(p.x + m.value, p.label, sp.nil?) }
    end

    def flags_of(e : Edge) : Int32
      e.value
    end

    # bytes both ways, and a struct holding them
    def reversed(b : Bytes) : Bytes
      b.dup.reverse!
    end

    def blob_size(b : Blob) : Int32
      b.bytes.try(&.size) || -1
    end

    def blob_of(key : String, n : Int32) : Blob
      Blob.new(key, n < 0 ? nil : Bytes.new(n) { |i| i.to_u8! })
    end

    def outer_of(o : Outer) : Outer
      Outer.new(Inner.new(o.inner.n + 1), o.mode, o.tint)
    end

    def tied(t : Tied) : Int32
      t.color.r.to_i + t.color.g
    end

    def twice(t : Twice) : Int32
      t.a
    end

    def shadow(s : Shadow) : Int32
      s.n
    end

    # a struct crossing toward the foreign side only: answered, never taken
    def partial(n : Int32) : Partial
      Partial.new(n)
    end

    def partial_n(p : Partial) : Int32
      p.n
    end

    def partials(n : Int32 = 0, p : Array(Partial)? = nil) : Int32
      n
    end

    def holder_of(n : Int32) : Holder
      Holder.new(Partial.new(n))
    end

    def holder_n(h : Holder) : Int32
      h.part.n
    end

    # crymbleui's ThemeData: a struct of Colors, crossing toward the foreign side only (its `all_colors`)
    def theme_of(dark : Bool) : ThemeData
      Theme.current
    end

    def theme_named(t : ThemeData) : String
      t.name
    end

    def defaults_of(d : Defaults) : Defaults
      d
    end

    def cycle_a(c : CycleA) : Int32
      c.x
    end

    def cycle_b(c : CycleB) : Int32
      c.y
    end

    def ring(r : Ring1) : Int32
      r.x
    end

    def selfish(s : Selfish) : Int32
      s.x
    end

    def referrer(r : Referrer) : Int32
      r.n
    end

    def worded(w : Worded) : Worded
      w
    end

    def maybe(m : Maybe) : Maybe
      m
    end
  end

  # the composable rule over the spec's owner: its block builders, each a twin or why not (Composites::NOT_COMPOSABLE)
  composites_of(::KindsSpec::Owner)

  derive([::KindsSpec::Owner], [::KindsSpec::Nothing], [::KindsSpec::Nothing], [::KindsSpec::Ask], [::KindsSpec::Nothing], [::KindsSpec::Nothing])

  # A GenApp whose builders are the spec's (its replay overrides GenApp's)
  class App < CrymbleUIHost::GenApp
    include Owner
    include ElementReplay
  end

  class Calls < CrymbleUIHost::Calls
    include Ask
    include CallReplay
  end

  class_getter dump : Enc::Dump { Enc::Dump.new(Vocabulary.dump) }
end
