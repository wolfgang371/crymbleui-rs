require "crymble-ui"
# THE LIBRARY'S REQUIRES (docs/dump_format.md, "What makes the dump"): crymbleui's testing files the static library
# links for its headless app, Driver, targets and counters (the testing API). They come BEFORE the derivation
# because they add vocabulary (test_only_api.cr reopens Color: `red`, `green`, `blue`, `add_brightness`), and every
# program that derives - the dump tool, the specs, the static entry - requires them through this file, so the dump and
# its hash are the library's.
require "crymble-ui/testing/test_font"
require "crymble-ui/testing/test_clipboard"
require "crymble-ui/testing/test_renderer"
require "crymble-ui/testing/driver"
require "crymble-ui/testing/gui_test_helpers"
require "crymble-ui/testing/perf_counters"

# The host's own owners of vocabulary: their public defs are derived as crymbleui's are. Each is
# a module; the replay includes it where its defs are called.
module CrymbleUIHost
  # crymbleui's names, unqualified, as a Crystal app reads them: a replayed signature's default (`Color.white`,
  # `Theme.current.text_default`) is evaluated here, where its call is replayed
  include CrymbleUI

  # THE FOREIGN SIDE as the host asks it: a build, an event, and a custom widget's measure and paint (the
  # boundary's callbacks, implemented over them by `Host`). Its defs are the vocabulary's fifth owner, for TYPES only:
  # the value structs they take and answer (BoxConstraints, Size, Rect) are the foreign side's too, so they are in the
  # dump with their methods, and no line is written for the defs themselves.
  abstract class Foreign
    # One encoded build; the bytes stay valid until the next call
    abstract def build_bytes : Bytes

    # An action or a command block fired: its slot and its payload, encoded by the block's types; true when the
    # foreign side asks for a rebuild, nil when it ran none of the app's code (a worker's mailbox tick that found
    # nothing queued: nothing the app's matrices answer can have changed)
    abstract def event(slot : UInt32, payload : Bytes) : Bool?

    # How many custom widget kinds the foreign side's registry holds now: it numbers its kinds 0, 1, .. in the order it
    # first uses them, once for the process, and never gives one back. Asked only when a stream holds a kind at or past
    # the count it answered last; a kind at or past the answer is refused. 0: this foreign side places no custom widget
    def kinds : UInt32
      0_u32
    end

    # A custom widget's size within `constraints`: the foreign side's widget of `kind`, made from `data`, measures
    def measure(kind : UInt32, data : Bytes, constraints : BoxConstraints) : Size
      raise Refusal.new("custom widget kind #{kind}: this foreign side places no custom widget")
    end

    # A custom widget's paint list at `bounds` (emitter ops, docs/dump_format.md "The streams"), handed to the block
    # while it is valid; the block's primitives are the answer
    def paint(kind : UInt32, data : Bytes, bounds : Rect, & : Bytes -> Array(DrawPrimitive)) : Array(DrawPrimitive)
      raise Refusal.new("custom widget kind #{kind}: this foreign side places no custom widget")
    end

    # The foreign side's grid behind lens `lens` of the current build (host/docs/dump_format.md, "Matrices"): its
    # structure (`row` -1), or its cell at `row`, `col` (the u32 id it keeps the cell's actions under, then ONE element,
    # encoded as a build's); the bytes stay valid until the next grid call
    def grid(lens : UInt32, row : Int32, col : Int32) : Bytes
      raise Refusal.new("matrix lens #{lens}: this foreign side places no matrix")
    end

    # The spans (merged cells) of the foreign side's grid behind lens `lens` of the current build for the `rows` x `cols`
    # cells from `row`, `col` - a tile, clipped to the counts - by span def `k` (the dump's `span` lines;
    # host/docs/dump_format.md, "Merged cells"): u8 0 (it answers none), or u8 1 and each cell's box row by row, four
    # i32 r0, c0, r1, c1 (-1 0 0 0: its default's); the bytes stay valid until the next answer
    def spans(lens : UInt32, k : UInt32, row : Int32, col : Int32, rows : Int32, cols : Int32) : Bytes
      Bytes[0]
    end

    # The answer of def `k` of the matrix adapter's answers (the dump's `grid answer` and `grid write` lines, in order;
    # host/docs/dump_format.md, "The adapter") of the foreign side's grid behind lens `lens` to the def's arguments
    # (`args`): u8 0 (its default answers: crymbleui's), or u8 1 and the value; the bytes stay valid until the next answer
    def adapter(lens : UInt32, k : UInt32, args : Bytes) : Bytes
      Bytes[0]
    end

    # The answer of the foreign side's function of slot `slot` of the live build (a `fn` argument: multi-select
    # combo_box's `summary:`) to `args`, its inputs encoded by their kinds; the bytes, its answer's kind, stay valid
    # until the next answer
    def answer(slot : UInt32, args : Bytes) : Bytes
      raise Refusal.new("function slot #{slot}: this foreign side places no function argument")
    end

    # The window's background as the foreign app answers crymbleui's `App#app_background_color`, asked every frame: its
    # bytes (`opt:struct:Color`, valid until the next answer), or none when the foreign app does not answer it (it keeps
    # crymbleui's default): then it is asked no more (host/docs/dump_format.md, "The background")
    def background : Bytes
      Bytes.empty
    end
  end

  # A theme's name, one of crymbleui's registry (`Theme.available`), as a Crystal app names one by its Symbol (Crystal
  # makes no Symbol from a string at run time). It crosses as its place in the registry: the dump lists the names when
  # it is made, as the enum `ThemeName`
  struct ThemeName
    getter symbol : Symbol

    def initialize(@symbol : Symbol)
    end

    # The registry's names, in its order
    def self.names : Array(Symbol)
      ::CrymbleUI::Theme.available
    end
  end

  # crymbleui's process-wide state, which a Crystal app reads and sets through class defs of crymbleui's modules from
  # anywhere: each owner here is a query owner whose CLASS defs are those (`Theme.set`), named by the owner's own name
  module Global
    # crymbleui's theme (`CrymbleUI::Theme`): one for the process, followed by every widget that does not set its own
    # colours
    module Theme
      # The theme now: its name, colours and constants (`Theme.current`)
      def self.current : ThemeData
        ::CrymbleUI::Theme.current
      end

      # Switch to the theme `name` (`Theme.set`): at once and process-wide; a widget whose colour follows the theme
      # repaints at the next frame, a colour an app read from `current` keeps its value until the app reads it again.
      # Refused inside a foreign build (Global.write)
      def self.set(name : ThemeName) : Nil
        Global.write("Theme.set")
        ::CrymbleUI::Theme.set(name.symbol)
      end
    end

    # whether a foreign build is being written now (one for the process, as the state is: a class variable of a module
    # has one copy, a class's one per subclass)
    @@building = false

    # The block's value: a foreign build being written (GenApp#build asks the foreign side for its bytes)
    def self.building(& : -> T) : T forall T
      outer, @@building = @@building, true
      begin
        yield
      ensure
        @@building = outer
      end
    end

    # A write of crymbleui's process-wide state (`call`, a Refusal naming it) refused while a foreign build is being
    # written: crymbleui replays that build after the foreign side returns it, so a switch written inside it would
    # reach the elements written before it (`cpu_monitor`'s theme colour), where in a Crystal build it would not
    def self.write(call : String) : Nil
      return unless @@building
      raise Refusal.new("#{call} belongs in a callback or in start, not in build: crymbleui replays a build after it " \
                        "returns, so a switch inside it would reach the elements written before it")
    end
  end

  # A custom widget as the foreign side writes it into a build: the kind its measure and paint answer for, its data
  # (the foreign widget's fields, encoded by the foreign side; the host never reads them) and its label (what names it
  # in its path id where it has no id, as a Crystal widget's `label` does; nil: its class)
  record ForeignData, kind : UInt32, data : Bytes, label : String? = nil

  # A drag's data as the foreign side writes it (`draggable(data:)`): an ordinary DragData - its type, the text its ghost
  # shows - with the foreign side's own bytes (the value of a drag type of its own), which the host keeps and hands back
  # in an `on_drop`, never reads
  class ForeignDragData < ::CrymbleUI::DragData
    getter data_type : String
    getter display_text : String?
    getter data : Bytes

    def initialize(@data_type : String, @display_text : String?, @data : Bytes)
    end
  end

  # Builders a foreign app places beside crymbleui's, for what a foreign app cannot hand over as a Crystal Widget
  module Builders
    # The foreign side this build is written by (the one its custom widgets ask)
    private abstract def foreign_side : ::CrymbleUIHost::Foreign

    # (the restrictions name the host's types in full: they resolve where the module is included)

    # A custom widget: an ordinary leaf whose measure and paint the foreign side answers; the block runs on a click
    def custom(widget : ::CrymbleUIHost::ForeignData, id : String? = nil, &block : -> Nil) : ::CrymbleUIHost::ForeignWidget
      w = ::CrymbleUIHost::ForeignWidget.new(foreign_side, widget, id, block)
      widget(w)
      w
    end

    # A custom widget that does nothing on a click
    def custom(widget : ::CrymbleUIHost::ForeignData, id : String? = nil) : ::CrymbleUIHost::ForeignWidget
      w = ::CrymbleUIHost::ForeignWidget.new(foreign_side, widget, id, nil)
      widget(w)
      w
    end

    # The adapter of the matrix a build places over the foreign side's grid behind `grid` (the matrix's id, else its
    # place among the matrices without one, keeps it across builds)
    private abstract def grid_adapter(grid : ::CrymbleUIHost::GridLens, id : String?) : ::CrymbleUI::Widgets::VirtualMatrix::MatrixAdapter

    # A VirtualMatrix over the foreign side's grid: crymbleui's own matrix, its other parameters those of its
    # constructor that takes an adapter, read here (a parameter crymbleui adds is offered with no change of the host)
    {% begin %}
      {% inits = ::CrymbleUI::VirtualMatrix.methods.select { |m| m.name == "initialize" && !m.args.empty? && m.args[0].name == "adapter" } %}
      {% raise "Builders: VirtualMatrix has #{inits.size} constructors that take an adapter first; one is wanted" unless inits.size == 1 %}
      {% rest = inits[0].args[1..] %}
      def virtual_matrix(adapter : ::CrymbleUIHost::GridLens, {{rest.splat}}) : ::CrymbleUI::VirtualMatrix
        m = ::CrymbleUI::VirtualMatrix.new(grid_adapter(adapter, id), {{rest.map { |a| "#{a.name}: #{a.name}".id }.splat}})
        widget(m)
        m
      end
    {% end %}

    # When the window's close is asked (its close button, Alt+F4), run the block instead of quitting; inside a
    # `window_panel`'s block, when that panel's close is asked, instead of closing it: crymbleui's `App#on_closed`. A
    # statement: it places no widget, and its block is a hook, kept as long as crymbleui keeps it (the app's until it is
    # set again, a panel's until its build is replaced)
    def on_closed(&block : -> Nil) : Nil
      super(&block)
      nil
    end

    # The container an unplaced element is made in: one that adopts nothing
    private abstract def nowhere : ::CrymbleUI::Widget

    # The build made `w` unplaced
    private abstract def unplaced_made(w : ::CrymbleUI::Widget) : Nil

    # A widget placed nowhere, as Crystal's `Button.new("Item")`: the block's one element is made and no container
    # adopts it, so it never has a parent. What a drag of a widget instance carries (crymbleui's `WidgetDragData`)
    def unplaced(&block : -> ::CrymbleUI::Widget) : ::CrymbleUI::Widget
      w = with_container(nowhere) { yield }
      unplaced_made(w)
      w
    end

    # Run the block whenever crymbleui derives the hover - every move of the pointer, and a frame after something under
    # a still pointer moved, not only when the hovered widget changes (`hovered_widget` tells which it is): crymbleui's
    # `App#on_hover_change`. A statement: it places no widget, and its block is a hook, the app's until it is set again
    def on_hover_change(&block : -> Nil) : Nil
      super(&block)
      nil
    end
  end

  # What a foreign callback asks crymbleui while it runs (a custom widget measuring its text). Asked outside every
  # callback, a query is refused: what it answers (the font) is the running app's.
  module Queries
    # A Refusal naming the query, unless a callback runs
    private abstract def answering(query : String) : Nil

    # The size of `text` at `font_scale`, as crymbleui measures a Text's
    def measure_text(text : String, font_scale : Int32) : Size
      answering({{@def.name.stringify}})
      Widget.measure_text(text, FontSizing.calculate_size(font_scale))
    end

    # The time now, formatted as `Time#to_s(format)` formats it: the local wall time in a window; in a headless session
    # a held one (Session.local_now) that only crymbleui's clock moves, so a test reads the same time on any machine
    def local_time(format : String) : String
      answering({{@def.name.stringify}})
      (::CrymbleUIHost::Session.local_now || Time.local).to_s(format)
    end
  end

  # What an action asks of the app outside its build: Crystal's `App#quit`, `App#after` and `App#every`. A command whose
  # block may run again answers the Timer that stops it (host/docs/dump_format.md, "Commands")
  module Commands
    # The app a command acts on, or a Refusal naming the command
    private abstract def app(command : String) : App

    # Close the window
    def quit : Nil
      app({{@def.name.stringify}}).quit
    end

    # Run the block once, after `delay`
    def after(delay : Time::Span, &block : -> Nil) : Nil
      app({{@def.name.stringify}}).after(delay, &block)
      nil
    end

    # Run the block every `interval`, until the Timer it answers is cancelled
    def every(interval : Time::Span, &block : -> Nil) : Timer
      app({{@def.name.stringify}}).every(interval, &block)
    end
  end
end
