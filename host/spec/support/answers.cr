# The todo app's gauge (rust/ports/src/gauge.rs) as a foreign side in Crystal answers it, for the specs' foreign sides
# (Enc::Foreign, the cross-check's, the cost bench's): its data as Rust writes it (value f64, color four u8, size
# f64; kind 0, the first custom widget a Rust build places), its measure and its paint list as the Rust gauge answers
# them, written with Enc from the dump. `include Twins::Answering` in a Foreign makes it answer them.
module Twins
  module Answers
    GAUGE = 0

    # A gauge's kind and data, as the build's `custom` element carries them
    def self.gauge(value : Float64, size : Float64, color = CrymbleUI::Color.new(0x30, 0x80, 0xff)) : Enc::V
      w = CrymbleUIHost::Writer.new
      w.f64(value)
      {color.r, color.g, color.b, color.a}.each { |c| w.u8(c) }
      w.f64(size)
      [GAUGE, w.to_slice.dup] of Enc::V
    end

    private def self.read(kind : UInt32, data : Bytes) : {Float64, CrymbleUI::Color, Float64}
      raise "the specs' foreign side has no custom widget kind #{kind}" unless kind == GAUGE
      r = CrymbleUIHost::Reader.new(data)
      v = {r.f64, CrymbleUI::Color.new(r.u8, r.u8, r.u8, r.u8), r.f64}
      raise "a gauge's data has #{data.size} bytes" unless r.done?
      v
    end

    def self.measure(kind : UInt32, data : Bytes, c : CrymbleUI::BoxConstraints) : CrymbleUI::Size
      _, _, size = read(kind, data)
      c.constrain(CrymbleUI::Size.new(100 * size, 16 * size))
    end

    def self.paint(kind : UInt32, data : Bytes, b : CrymbleUI::Rect) : Bytes
      value, color, _ = read(kind, data)
      ui = Enc::Ui.new
      {
        {"fill_rect", {"bounds" => [0.0, 0.0, b.width, b.height] of Enc::V, "color" => [0x20, 0x20, 0x20, 255] of Enc::V}},
        {"fill_rect", {"bounds" => [2.0, 2.0, (b.width - 4) * value, b.height - 4] of Enc::V,
                       "color"  => [color.r.to_i, color.g.to_i, color.b.to_i, color.a.to_i] of Enc::V}},
        {"draw_text", {"text" => "#{(value * 100).round(:ties_away).to_i}%", "position" => [4.0, 2.0] of Enc::V,
                       "color" => [255, 255, 255, 255] of Enc::V, "font_scale" => -1}},
      }.each do |(name, args)|
        a = args.transform_values(&.as(Enc::V))
        ui.write(ui.pick(name, a, nil, false, "paint"), a, nil, nil) { }
      end
      ui.bytes.dup
    end
  end

  # A Foreign that answers the gauge's measure and paint
  module Answering
    # its registry: the gauge, kind 0
    def kinds : UInt32
      1_u32
    end

    def measure(kind : UInt32, data : Bytes, constraints : CrymbleUI::BoxConstraints) : CrymbleUI::Size
      Answers.measure(kind, data, constraints)
    end

    def paint(kind : UInt32, data : Bytes, bounds : CrymbleUI::Rect, & : Bytes -> Array(CrymbleUI::DrawPrimitive)) : Array(CrymbleUI::DrawPrimitive)
      yield Answers.paint(kind, data, bounds)
    end
  end
end
