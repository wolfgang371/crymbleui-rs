# The custom widgets of the Rust ports (rust/ports/src/gauge.rs, badge.rs) as a Crystal app writes them: a Widget
# subclass with a reactive property per field, its measure and its paint in Crystal. The twins of todo.cr and
# badges.cr place them with `widget(...)`; each counts its measures and paints, for the counter comparison, and with
# `Twins.counters` set (spec/bench/custom_cost.cr) the instructions in them.
require "crymble-ui/testing/perf_counters"

module Twins
  # The counters a cost bench opened (nil: nothing is measured)
  class_property counters : CrymbleUI::Testing::PerfCounters? = nil

  # The block's instructions added to `total`, when the counters are set
  def self.counted(total : Int64, & : -> T) : {T, Int64} forall T
    c = @@counters
    return {yield, total} unless c
    v = uninitialized T
    s = c.measure { v = yield }
    {v, total + s.exact_instructions}
  end

  class Gauge < CrymbleUI::Widget
    include CrymbleUI::PrimitiveBuilder
    include CrymbleUI::LeafLayout

    reactive_property value : Float64 = 0.0
    reactive_property color : CrymbleUI::Color = CrymbleUI::Color.new(0x30, 0x80, 0xff)
    reactive_property size : Float64 = 1.0
    class_property measures = 0_i64, paints = 0_i64, measure_instructions = 0_i64, paint_instructions = 0_i64

    def initialize(value : Float64 = 0.0, color : CrymbleUI::Color = CrymbleUI::Color.new(0x30, 0x80, 0xff),
                   size : Float64 = 1.0, id : String? = nil, &@action : -> Nil)
      super(id: id)
      self.value = value
      self.color = color
      self.size = size
    end

    def perform_measure(constraints : CrymbleUI::BoxConstraints) : CrymbleUI::Size
      Gauge.measures += 1
      v, Gauge.measure_instructions = Twins.counted(Gauge.measure_instructions) do
        constraints.constrain(CrymbleUI::Size.new(100 * size, 16 * size))
      end
      v
    end

    def to_primitives(bounds : CrymbleUI::Rect) : Array(CrymbleUI::DrawPrimitive)
      Gauge.paints += 1
      v, Gauge.paint_instructions = Twins.counted(Gauge.paint_instructions) { paint(bounds) }
      v
    end

    private def paint(bounds : CrymbleUI::Rect) : Array(CrymbleUI::DrawPrimitive)
      w = bounds.width
      h = bounds.height
      primitives do
        fill_rect(CrymbleUI::Rect.new(0, 0, w, h), CrymbleUI::Color.new(0x20, 0x20, 0x20))
        fill_rect(CrymbleUI::Rect.new(2, 2, (w - 4) * value, h - 4), color)
        draw_text("#{(value * 100).round(:ties_away).to_i}%", CrymbleUI::Vec2.new(4, 2), CrymbleUI::Color.white, -1)
      end
    end

    def on_click
      @action.call
    end
  end

  class Badge < CrymbleUI::Widget
    include CrymbleUI::PrimitiveBuilder
    include CrymbleUI::LeafLayout

    PAD_X = 8.0
    PAD_Y = 3.0

    reactive_property label : String = ""
    reactive_property font_scale : Int32 = 0
    reactive_property color : CrymbleUI::Color = CrymbleUI::Color.new(0x30, 0x80, 0xff)
    reactive_property text_color : CrymbleUI::Color = CrymbleUI::Color.white
    class_property measures = 0_i64, paints = 0_i64, measure_instructions = 0_i64, paint_instructions = 0_i64
    @action : Proc(Nil)? = nil

    def initialize(label : String, font_scale : Int32 = 0, color : CrymbleUI::Color = CrymbleUI::Color.new(0x30, 0x80, 0xff),
                   text_color : CrymbleUI::Color = CrymbleUI::Color.white, id : String? = nil, @action : Proc(Nil)? = nil)
      super(id: id)
      self.label = label
      self.font_scale = font_scale
      self.color = color
      self.text_color = text_color
    end

    private def text_size : CrymbleUI::Size
      CrymbleUI::Widget.measure_text(label, CrymbleUI::FontSizing.calculate_size(font_scale))
    end

    def perform_measure(constraints : CrymbleUI::BoxConstraints) : CrymbleUI::Size
      Badge.measures += 1
      v, Badge.measure_instructions = Twins.counted(Badge.measure_instructions) do
        t = text_size
        constraints.constrain(CrymbleUI::Size.new(t.width + 2 * PAD_X, t.height + 2 * PAD_Y))
      end
      v
    end

    def to_primitives(bounds : CrymbleUI::Rect) : Array(CrymbleUI::DrawPrimitive)
      Badge.paints += 1
      v, Badge.paint_instructions = Twins.counted(Badge.paint_instructions) { paint(bounds) }
      v
    end

    private def paint(bounds : CrymbleUI::Rect) : Array(CrymbleUI::DrawPrimitive)
      w = bounds.width
      h = bounds.height
      r = {h / 2, 6.0}.min
      t = text_size
      primitives do
        fill_rect(CrymbleUI::Rect.new(r, 0, w - 2 * r, h), color)
        fill_rect(CrymbleUI::Rect.new(0, r, w, h - 2 * r), color)
        { {r, r}, {w - r, r}, {r, h - r}, {w - r, h - r} }.each { |(x, y)| draw_circle(CrymbleUI::Vec2.new(x, y), r, color) }
        draw_text(label, CrymbleUI::Vec2.new((w - t.width) / 2, (h - t.height) / 2), text_color, font_scale)
      end
    end

    def on_click
      @action.try(&.call)
    end
  end
end
