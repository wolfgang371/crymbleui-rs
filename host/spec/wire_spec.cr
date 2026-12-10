require "./spec_helper"
require "./support/kinds"

# Generated values of every wire kind: a value encoded and decoded is the value, and the check pass
# reads exactly the bytes the value took; every proper prefix of an encoding is refused (each kind is self-delimiting)
module Gen
  def self.value(rng : Random, t : T.class) forall T
    {% begin %}
      {% if T.union? %}
        rng.rand(3) == 0 ? nil : value(rng, {{T.union_types.reject { |x| x == ::Nil }[0]}})
      {% elsif T == ::String %}
        String.build { |io| rng.rand(6).times { io << ['a', 'ß', '✓', '😀', ' ', '"', '\0'][rng.rand(7)] } }
      {% elsif T == ::Int32 %}
        [0, -1, Int32::MIN, Int32::MAX, rng.rand(Int32::MIN..Int32::MAX)][rng.rand(5)]
      {% elsif T == ::UInt8 %}
        rng.rand(UInt8::MIN..UInt8::MAX)
      {% elsif T == ::Float64 %}
        [0.0, -0.0, Float64::INFINITY, -Float64::INFINITY, Float64::NAN, Float64::MIN_POSITIVE, rng.rand * 1e6 - 5e5][rng.rand(7)]
      {% elsif T == ::Bool %}
        rng.rand(2) == 0
      {% elsif T == ::Bytes %}
        Bytes.new([0, 1, 3, rng.rand(300)][rng.rand(4)]) { [0_u8, 255_u8, rng.rand(UInt8::MIN..UInt8::MAX)][rng.rand(3)] }
      {% elsif T == ::Time::Span %}
        Time::Span.new(nanoseconds: [0_i64, -1_i64, 999_999_999_i64, Int64::MAX // 2, rng.rand(-10_i64**15..10_i64**15)][rng.rand(5)])
      {% elsif T.annotation(Flags) %}
        T.new(rng.rand(T::All.value + 1))
      {% elsif T < ::Enum %}
        T.values.sample(rng)
      {% elsif T.name(generic_args: false) == "Array" %}
        Array({{T.type_vars[0]}}).new(rng.rand(4)) { value(rng, {{T.type_vars[0]}}) }
      {% elsif T.name(generic_args: false) == "Set" %}
        Array({{T.type_vars[0]}}).new(rng.rand(5)) { value(rng, {{T.type_vars[0]}}) }.to_set
      {% elsif T == ::CrymbleUI::Color %}
        CrymbleUI::Color.new(value(rng, UInt8), value(rng, UInt8), value(rng, UInt8), value(rng, UInt8))
      {% elsif T == ::CrymbleUI::Rect %}
        CrymbleUI::Rect.new(value(rng, Float64), value(rng, Float64), value(rng, Float64), value(rng, Float64))
      {% elsif T == ::KindsSpec::Pt %}
        KindsSpec::Pt.new(value(rng, Int32), value(rng, String), value(rng, Bool))
      {% elsif T == ::KindsSpec::Blob %}
        KindsSpec::Blob.new(value(rng, String), value(rng, Bytes?))
      {% elsif T == ::KindsSpec::Outer %}
        KindsSpec::Outer.new(KindsSpec::Inner.new(value(rng, Int32)), value(rng, KindsSpec::Mode), value(rng, CrymbleUI::Color?))
      {% else %}
        {% raise "no generator for #{T}" %}
      {% end %}
    {% end %}
  end
end

private def encode(v, t : T.class) : Bytes forall T
  w = CrymbleUIHost::Writer.new
  CrymbleUIHost::Wire.write(w, v, T)
  w.to_slice.dup
end

private def round_trips(t : T.class, n = 200) forall T
  rng = Random.new(42)
  n.times do
    v = Gen.value(rng, T)
    bytes = encode(v, T)
    r = CrymbleUIHost::Reader.new(bytes)
    CrymbleUIHost::Wire.check(r, T)
    r.pos.should eq bytes.size
    r = CrymbleUIHost::Reader.new(bytes)
    back = CrymbleUIHost::Wire.read(r, T)
    r.done?.should be_true
    encode(back, T).should eq bytes # the identity, NaN and -0.0 included (compared as bytes)
    back.should eq v unless bytes.size > 0 && v.inspect.includes?("NaN")
    (0...bytes.size).each do |cut|
      expect_raises(CrymbleUIHost::Refusal) { CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(bytes[0, cut]), T) }
    end
  end
end

describe CrymbleUIHost::Wire do
  {% for t in [String, Int32, UInt8, Float64, Bool, Time::Span, KindsSpec::Mode, KindsSpec::Edge, CrymbleUI::TextAlign,
               CrymbleUI::Color, CrymbleUI::Rect, KindsSpec::Pt, String?, Int32?, CrymbleUI::Color?, Time::Span?,
               KindsSpec::Mode?, Array(String), Array(CrymbleUI::Color), Array(Array(Int32)), Array(KindsSpec::Pt),
               Array(Float64)?, Array(String?), Array(Array(KindsSpec::Edge)), Set(Int32), Set(KindsSpec::Mode), Bytes, Bytes?, Array(Bytes),
               KindsSpec::Blob, KindsSpec::Outer] %}
    it "round-trips {{t}}, and refuses every truncation of it" do
      round_trips({{t}})
    end
  {% end %}

  it "writes each kind with its width, little-endian, as docs/dump_format.md fixes it" do
    encode(0x01020304, Int32).should eq Bytes[4, 3, 2, 1]
    encode(1.0, Float64).should eq Bytes[0, 0, 0, 0, 0, 0, 0xF0, 0x3F]
    encode(7_u8, UInt8).should eq Bytes[7]
    encode(true, Bool).should eq Bytes[1]
    encode("é", String).should eq Bytes[2, 0, 0, 0, 0xC3, 0xA9]
    encode(KindsSpec::Mode::C, KindsSpec::Mode).should eq Bytes[0xFE, 0xFF, 0xFF, 0xFF]
    encode(nil, String?).should eq Bytes[0]
    encode("", String?).should eq Bytes[1, 0, 0, 0, 0]
    encode([1, 2], Array(Int32)).should eq Bytes[2, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0]
    encode(-1500.milliseconds, Time::Span).should eq Bytes.new(8).tap { |b| IO::ByteFormat::LittleEndian.encode(-1_500_000_000_i64, b) }
    encode(CrymbleUI::Color.new(1, 2, 3), CrymbleUI::Color).should eq Bytes[1, 2, 3, 255]
    encode(Bytes[0, 9, 0], Bytes).should eq Bytes[3, 0, 0, 0, 0, 9, 0]
    encode(Bytes.empty, Bytes).should eq Bytes[0, 0, 0, 0]
    encode(KindsSpec::Blob.new("k", Bytes[0]), KindsSpec::Blob).should eq Bytes[1, 0, 0, 0, 107, 1, 1, 0, 0, 0, 0]
    encode(KindsSpec::Blob.new("k"), KindsSpec::Blob).should eq Bytes[1, 0, 0, 0, 107, 0]
    encode(KindsSpec::Pt.new(-1, "a", false), KindsSpec::Pt).should eq Bytes[0xFF, 0xFF, 0xFF, 0xFF, 1, 0, 0, 0, 97, 0]
    encode(CrymbleUIHost::ForeignData.new(7_u32, Bytes[9], "a"), CrymbleUIHost::ForeignData).should eq Bytes[7, 0, 0, 0, 1, 1, 0, 0, 0, 97, 1, 0, 0, 0, 9]
    encode(CrymbleUIHost::ForeignData.new(7_u32, Bytes[9]), CrymbleUIHost::ForeignData).should eq Bytes[7, 0, 0, 0, 0, 1, 0, 0, 0, 9]
  end

  it "refuses what no value of the kind encodes: a Bool or nil tag other than 0/1, no member, bad UTF-8, a count too large" do
    refuses = ->(bytes : Bytes, check : CrymbleUIHost::Reader -> Nil) do
      expect_raises(CrymbleUIHost::Refusal) { check.call(CrymbleUIHost::Reader.new(bytes)) }
    end
    refuses.call(Bytes[2], ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.check(r, Bool) })
    refuses.call(Bytes[2, 0], ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.check(r, String?) })
    refuses.call(Bytes[4, 0, 0, 0], ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.check(r, KindsSpec::Mode) })
    refuses.call(Bytes[8, 0, 0, 0], ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.check(r, KindsSpec::Edge) })
    refuses.call(Bytes[2, 1, 2, 3, 4], ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.check(r, CrymbleUI::Color?) })
    # a custom widget named by its kind's name where none was sent for the kind, or a label tag beyond the four
    expect_raises(CrymbleUIHost::Refusal, /a custom widget named by its kind's name, which was never sent for kind 77/) do
      CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(Bytes[77, 0, 0, 0, 3, 1, 0, 0, 0, 9]), CrymbleUIHost::ForeignData)
    end
    expect_raises(CrymbleUIHost::Refusal, /a custom widget's label tag is 0 to 3, not 4/) do
      CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(Bytes[0, 0, 0, 0, 4, 1, 0, 0, 0, 9]), CrymbleUIHost::ForeignData)
    end
    refuses.call(Bytes[0xFF, 0xFF, 0xFF, 0x7F, 0], ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.check(r, Array(UInt8)) })
    [Bytes[1, 0, 0, 0, 0xFF], Bytes[2, 0, 0, 0, 0xC0, 0x80], Bytes[3, 0, 0, 0, 0xED, 0xA0, 0x80],
     Bytes[4, 0, 0, 0, 0xF4, 0x90, 0x80, 0x80], Bytes[2, 0, 0, 0, 0xE2, 0x9C], Bytes[1, 0, 0, 0, 0x80]].each do |bytes|
      refuses.call(bytes, ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.check(r, String) })
    end
    CrymbleUIHost::Reader.utf8?("ok ß ✓ 😀 \u{10FFFF}".to_slice).should be_true
  end

  it "keeps a kind's name only from a stream it read (accepted whole): a refused stream names nothing" do
    w = CrymbleUIHost::Writer.new
    kind = CrymbleUIHost::Wire.kinds_known # a kind no stream named
    side = RegistrySide.new.tap(&.held = kind + 1)
    named = ->(tag : UInt8) do
      w.clear
      w.u32(kind)
      w.u8(tag)
      w.str("Pip") if tag == 2_u8
      w.bytes(Bytes[9])
      w.to_slice.dup
    end
    # a stream that names the kind, then a later widget of it by the kind alone: accepted whole...
    r = CrymbleUIHost::Reader.new(named.call(2_u8) + named.call(3_u8), side)
    2.times { CrymbleUIHost::Wire.check(r, CrymbleUIHost::ForeignData) }
    # ...but refused after it (a truncated value): never read, so the name is not kept
    expect_raises(CrymbleUIHost::Refusal, /truncated/) { CrymbleUIHost::Wire.check(r, Int32) }
    CrymbleUIHost::Wire.kind_name(kind).should be_nil
    expect_raises(CrymbleUIHost::Refusal, /a custom widget named by its kind's name, which was never sent for kind #{kind}/) do
      CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(named.call(3_u8)), CrymbleUIHost::ForeignData)
    end
    # read once accepted: kept, and a later stream names the kind by the kind alone
    bytes = named.call(2_u8)
    CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(bytes, side), CrymbleUIHost::ForeignData)
    d = CrymbleUIHost::Wire.read(CrymbleUIHost::Reader.new(bytes), CrymbleUIHost::ForeignData)
    d.label.should eq "Pip"
    CrymbleUIHost::Wire.kind_name(kind).should eq "Pip"
    known = named.call(3_u8)
    CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(known), CrymbleUIHost::ForeignData)
    CrymbleUIHost::Wire.read(CrymbleUIHost::Reader.new(known), CrymbleUIHost::ForeignData).label.should eq "Pip"
  end

  it "bounds a kind by the foreign side's own registry: asked only past the count it told last, one at or past it refused by name" do
    side = RegistrySide.new
    widget = ->(kind : UInt32, tag : UInt8) do
      w = CrymbleUIHost::Writer.new
      w.u32(kind)
      w.u8(tag)
      w.str("Far") unless tag == 0_u8
      w.bytes(Bytes[1])
      CrymbleUIHost::Reader.new(w.to_slice.dup, side)
    end
    decoration = ->(kind : UInt32) do
      w = CrymbleUIHost::Writer.new
      w.u32(kind)
      w.bytes(Bytes[1])
      CrymbleUIHost::Reader.new(w.to_slice.dup, side)
    end
    known = CrymbleUIHost::Wire.kinds_known
    # ten kinds no stream showed the host (first used by builds that never reached it): the last of them is accepted
    side.held = known + 10
    CrymbleUIHost::Wire.check(widget.call(known + 9, 0_u8), CrymbleUIHost::ForeignData)
    {side.asked, CrymbleUIHost::Wire.kinds_known}.should eq({1, known + 10})
    # kinds below the count told: the foreign side is not asked
    CrymbleUIHost::Wire.check(widget.call(known, 1_u8), CrymbleUIHost::ForeignData)
    CrymbleUIHost::Wire.check(decoration.call(known + 8), CrymbleUIHost::ForeignDecoration)
    side.asked.should eq 1
    # at the count: refused by name, whatever its label, and a decoration whose foreground's kind is at it
    {0_u8, 1_u8, 2_u8}.each do |tag|
      expect_raises(CrymbleUIHost::Refusal, /custom widget kind #{known + 10} is not in the foreign side's registry, which holds #{known + 10} kinds \(numbered from 0, in the order it first uses them\)/) do
        CrymbleUIHost::Wire.check(widget.call(known + 10, tag), CrymbleUIHost::ForeignData)
      end
    end
    expect_raises(CrymbleUIHost::Refusal, /custom widget kind #{known + 10} is not in the foreign side's registry/) do
      CrymbleUIHost::Wire.check(decoration.call(known + 9), CrymbleUIHost::ForeignDecoration)
    end
    expect_raises(CrymbleUIHost::Refusal, /custom widget kind 4294967296 is not in the foreign side's registry/) do
      CrymbleUIHost::Wire.check(decoration.call(UInt32::MAX), CrymbleUIHost::ForeignDecoration) # no wrap to kind 0
    end
    {side.asked, CrymbleUIHost::Wire.kinds_known}.should eq({6, known + 10}) # each asked again: a registry grows
    # the registry grew: asked again, accepted
    side.held = known + 12
    CrymbleUIHost::Wire.check(decoration.call(known + 10), CrymbleUIHost::ForeignDecoration)
    {side.asked, CrymbleUIHost::Wire.kinds_known}.should eq({7, known + 12})
    # a stream of no foreign side: it numbers no kinds
    expect_raises(CrymbleUIHost::Refusal, /custom widget kind #{known + 12} is not in the foreign side's registry, which holds 0 kinds/) do
      w = CrymbleUIHost::Writer.new
      w.u32(known + 12)
      w.u8(0_u8)
      w.bytes(Bytes[1])
      CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(w.to_slice.dup), CrymbleUIHost::ForeignData)
    end
    # a count past the most the host keeps names for (the foreign side's word, like any of its bytes): refused, not kept
    side.held = 70_000_u32
    expect_raises(CrymbleUIHost::Refusal, /the foreign side's registry holds 70000 custom widget kinds: more than the 65536 the host keeps names for/) do
      CrymbleUIHost::Wire.check(widget.call(known + 12, 2_u8), CrymbleUIHost::ForeignData)
    end
    CrymbleUIHost::Wire.kinds_known.should eq known + 12
  end

  it "takes a foreign side without a registry of its own (no `kinds`) as holding none: its custom widget is refused by name" do
    side = SampleSide.new
    side.kinds.should eq 0
    kind = CrymbleUIHost::Wire.kinds_known
    w = CrymbleUIHost::Writer.new
    w.u32(kind)
    w.u8(0_u8)
    w.bytes(Bytes[1])
    expect_raises(CrymbleUIHost::Refusal, /custom widget kind #{kind} is not in the foreign side's registry, which holds 0 kinds/) do
      CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(w.to_slice.dup, side), CrymbleUIHost::ForeignData)
    end
  end

  it "writes a Set's members in its order, reads them into a set, and refuses one that holds a member twice" do
    encode(Set{3, 1}, Set(Int32)).should eq Bytes[2, 0, 0, 0, 3, 0, 0, 0, 1, 0, 0, 0]
    r = CrymbleUIHost::Reader.new(Bytes[2, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0])
    CrymbleUIHost::Wire.read(r, Set(Int32)).should eq Set{3, 1}
    expect_raises(CrymbleUIHost::Refusal, /member at position 2 \(from 0\) is one it holds already/) do
      CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(Bytes[3, 0, 0, 0, 5, 0, 0, 0, 9, 0, 0, 0, 5, 0, 0, 0]), Set(Int32))
    end
  end

  it "reads bytes as a copy: the stream they came in is borrowed" do
    stream = Bytes[2, 0, 0, 0, 5, 6]
    b = CrymbleUIHost::Wire.read(CrymbleUIHost::Reader.new(stream), Bytes)
    stream[4] = 0_u8
    b.should eq Bytes[5, 6]
  end

  it "reads a foreign drag as an ordinary DragData that keeps its bytes, and writes any DragData by its type and text" do
    bytes = Bytes[1, 1, 0, 0, 0, 102, 1, 1, 0, 0, 0, 98, 1, 0, 0, 0, 9]
    r = CrymbleUIHost::Reader.new(bytes)
    CrymbleUIHost::Wire.check(r, CrymbleUI::DragData)
    r.done?.should be_true
    d = CrymbleUIHost::Wire.read(CrymbleUIHost::Reader.new(bytes), CrymbleUI::DragData)
    d.should be_a(CrymbleUIHost::ForeignDragData)
    {d.data_type, d.display_text}.should eq({"f", "b"})
    encode(d, CrymbleUI::DragData).should eq bytes
    # a drag of a widget crosses by its handle, its type and its text; where no handle can name it, it is refused
    item = CrymbleUI::WidgetDragData.new(CrymbleUI::Button.new("Item"))
    w = CrymbleUIHost::Writer.new
    w.drags = SampleDrags.new
    CrymbleUIHost::Wire.write(w, item, CrymbleUI::DragData)
    w.to_slice.should eq Bytes[2, 3, 0, 0, 0, 2, 0, 0, 0, 6, 0, 0, 0] + "widget".to_slice + Bytes[1, 4, 0, 0, 0] + "Item".to_slice
    expect_raises(CrymbleUIHost::Refusal, /a drag of a widget where no handle can name it/) { encode(item, CrymbleUI::DragData) }
    (0...bytes.size).each do |cut|
      expect_raises(CrymbleUIHost::Refusal) { CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(bytes[0, cut]), CrymbleUI::DragData) }
    end
    expect_raises(CrymbleUIHost::Refusal, /a drag's tag is 0 \(a text\), 1 or 2 \(a widget\), not 3/) do
      CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(Bytes[3, 0, 0, 0, 0]), CrymbleUI::DragData)
    end
  end

  it "carries crymbleui's TextDragData as itself both ways, told apart by the wire, not by the type a drag names" do
    text = Bytes[0, 1, 0, 0, 0, 120] # the foreign side's text drag ("x"): its tag, its text
    r = CrymbleUIHost::Reader.new(text)
    CrymbleUIHost::Wire.check(r, CrymbleUI::DragData)
    r.done?.should be_true
    d = CrymbleUIHost::Wire.read(CrymbleUIHost::Reader.new(text), CrymbleUI::DragData)
    # what an ordinary widget written with `is_a?(TextDragData)` (drop_target.cr's own example) takes
    d.as?(CrymbleUI::TextDragData).try(&.text).should eq "x"
    encode(CrymbleUI::TextDragData.new("x"), CrymbleUI::DragData).should eq text
    (0...text.size).each do |cut|
      expect_raises(CrymbleUIHost::Refusal) { CrymbleUIHost::Wire.check(CrymbleUIHost::Reader.new(text[0, cut]), CrymbleUI::DragData) }
    end
    # a drag of the foreign side's own whose type is "text" stays its own
    own = Bytes[1, 4, 0, 0, 0] + "text".to_slice + Bytes[1, 1, 0, 0, 0, 120, 1, 0, 0, 0, 9]
    o = CrymbleUIHost::Wire.read(CrymbleUIHost::Reader.new(own), CrymbleUI::DragData)
    o.is_a?(CrymbleUI::TextDragData).should be_false
    {o.data_type, o.display_text}.should eq({"text", "x"})
    encode(o, CrymbleUI::DragData).should eq own
  end

  it "refuses a count or a length the rest of the bytes cannot hold, in the reading pass too, before it allocates" do
    lie = ->(rest : Bytes) { Bytes[0xFF, 0xFF, 0xFF, 0x7F] + rest }
    reads = ->(bytes : Bytes, read : CrymbleUIHost::Reader -> Nil) do
      expect_raises(CrymbleUIHost::Refusal, /cannot fit|truncated/) { read.call(CrymbleUIHost::Reader.new(bytes)) }
    end
    reads.call(lie.call(Bytes[1, 2]), ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.read(r, Array(String)); nil })
    reads.call(lie.call(Bytes[1, 2]), ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.read(r, Array(UInt8)); nil })
    reads.call(Bytes[1, 0, 0, 0] + lie.call(Bytes.empty), ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.read(r, Array(Array(Float64))); nil })
    reads.call(lie.call(Bytes[1]), ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.read(r, String); nil })
    reads.call(lie.call(Bytes[1]), ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.read(r, Bytes); nil })
    reads.call(lie.call(Bytes[1]), ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.check(r, Bytes); nil })
    reads.call(Bytes[0, 0, 0, 0, 0] + lie.call(Bytes[1]), ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.read(r, CrymbleUIHost::ForeignData); nil })
    reads.call(Bytes[0, 0, 0, 0, 1] + lie.call(Bytes[1]), ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::Wire.read(r, CrymbleUIHost::ForeignData); nil })
  end
end

# A foreign side that keeps the last event's payload
class SampleSide < CrymbleUIHost::Foreign
  getter last = Bytes.empty

  def build_bytes : Bytes
    Bytes.empty
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    @last = payload.dup
    false
  end
end

# What the samples' widget drags are named against: any widget is build 3's handle 2
class SampleDrags
  include CrymbleUIHost::WidgetDrags

  def check_dragged(r : CrymbleUIHost::Reader, generation : UInt32, index : UInt32) : Nil
  end

  def dragged(index : UInt32) : CrymbleUI::Widget
    raise "the samples read no widget"
  end

  def drag_handle(w : CrymbleUI::Widget) : {UInt32, UInt32}
    {3_u32, 2_u32}
  end
end

# A foreign side whose registry holds `held` custom widget kinds; it counts the times the host asked
class RegistrySide < CrymbleUIHost::Foreign
  property held = 0_u32
  getter asked = 0

  def kinds : UInt32
    @asked += 1
    @held
  end

  def build_bytes : Bytes
    Bytes.empty
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    false
  end
end

# A custom widget's value as the host checks it, then reads it: its kind, its label, its data
private def foreign_read(r : CrymbleUIHost::Reader) : {UInt32, String?, Bytes}
  at = r.pos
  CrymbleUIHost::Wire.check(r, CrymbleUIHost::ForeignData)
  d = CrymbleUIHost::Wire.read(CrymbleUIHost::Reader.new(r.since(at)), CrymbleUIHost::ForeignData)
  {d.kind, d.label, d.data}
end

# THE WIRE'S SAMPLES (rust/crymbleui/wire.samples): the host's bytes of each form's sample, under its own revision;
# the crate's test compares the crate's bytes with the same lines (and that the dump uses no form without one)
describe "the wire's samples" do
  # The callbacks are no line's bytes: the dump names them, read from the struct the foreign side hands over, so the
  # hash both halves compare at start covers their shape - a callback added or moved is another vocabulary, whatever
  # the revision says, and the crate's struct must follow the dump to compile (its CALLBACKS)
  it "leave the callbacks to the dump: its `callbacks` line names the struct's fields in order, and the hash covers it" do
    dump = CrymbleUIHost::Vocabulary.dump
    dump.lines.select(&.starts_with?("callbacks")).should eq ["callbacks user build event measure paint grid answer kinds"]
    sizeof(LibCrymbleUI::Callbacks).should eq 8 * sizeof(Void*)
    CrymbleUIHost.hash_of(dump.sub(/^callbacks .*$/m, "callbacks user build event measure paint grid answer")).should_not eq CrymbleUIHost::Vocabulary.hash
  end

  it "are the host's bytes of each form, recorded under this host's wire revision" do
    lines = File.read("#{__DIR__}/../../rust/crymbleui/wire.samples").lines.reject { |l| l.empty? || l.starts_with?('#') }
    unless lines.first == "wire #{CrymbleUIHost::WIRE_REVISION}"
      fail "wire.samples is #{lines.first.inspect}, this host writes wire #{CrymbleUIHost::WIRE_REVISION}: record each form's bytes of the host's revision"
    end
    w = CrymbleUIHost::Writer.new
    m = CrymbleUIHost::Wire
    left = SampleSide.new
    left_app = CrymbleUIHost::GenApp.new(left)
    samples = {
      "str"     => -> { m.write(w, "aé", String) },
      "i32"     => -> { m.write(w, -2, Int32) },
      "u8"      => -> { m.write(w, 200_u8, UInt8) },
      "bool"    => -> { m.write(w, true, Bool) },
      "f64"     => -> { m.write(w, 1.5, Float64) },
      "span"    => -> { m.write(w, 1.5.seconds, Time::Span) },
      "enum"    => -> { m.write(w, CrymbleUI::CheckState::Indeterminate, CrymbleUI::CheckState) },
      "struct"  => -> { m.write(w, CrymbleUI::Color.new(1, 2, 3, 255), CrymbleUI::Color) },
      "opt"     => -> { m.write(w, -2, Int32?) },
      "arr"     => -> { m.write(w, [1, 2], Array(Int32)) },
      "set"     => -> { m.write(w, Set{1, 3}, Set(Int32)) },
      "bytes"   => -> { m.write(w, Bytes[0, 9], Bytes) },
      "drag"    => -> { m.write(w, CrymbleUIHost::ForeignDragData.new("f", "b", Bytes[9]), CrymbleUI::DragData) },
      # a drag of a widget, crossing to the foreign side: build 3's handle 2, its type and text
      "dragwidget" => -> { w.drags = SampleDrags.new; m.write(w, CrymbleUI::WidgetDragData.new(CrymbleUI::Button.new("Item")), CrymbleUI::DragData); w.drags = nil },
      "cb"      => -> { w.u32(7_u32) }, # an action's slot, read as one (Reader#slot)
      "fn"      => -> { w.u32(3_u32) }, # a function's slot, read as one (GenApp#check_function)
      "foreign" => -> { m.write(w, CrymbleUIHost::ForeignData.new(3_u32, Bytes[9], "b"), CrymbleUIHost::ForeignData) },
      "decoration" => -> { m.write(w, CrymbleUIHost::ForeignDecoration.new(3_u32, Bytes[9]), CrymbleUIHost::ForeignDecoration) },
      "grid"    => -> { m.write(w, CrymbleUIHost::GridLens.new(2_u32), CrymbleUIHost::GridLens) },
      # the event slot of a bound write: the binding at place 2 of the live build
      "bound" => -> { w.u32(CrymbleUIHost::GenApp::BOUND | 2_u32) },
      "timer"   => -> { w.u32(5_u32) }, # a timer's handle, as Calls writes and reads it (a u32 of the app's own)
      # the head of a cell action's payload: the cell under id 5, its action 1
      "cellaction" => -> { CrymbleUIHost::CellOrigin.new(1, 2, 3, 5_u32).write_head(w, 1_u32) },
      # the payload of cells that left: the ids 5 and 7
      "cellsleft" => -> { left_app.cells_left([5_u32, 7_u32]); left.last.each { |b| w.u8(b) } },
      # the payload of hooks that left: the hooks 0xC000_0002 and 0xC000_0005
      "hooksleft" => -> { left_app.hooks_left([0xC000_0002_u32, 0xC000_0005_u32]); left.last.each { |b| w.u8(b) } },
      # find's answer: build 3, handle 2
      "found" => -> { CrymbleUIHost::HandleCalls.write_found(w, {3_u32, 2_u32}) },
      # find_all's answer: handles 4 and 7
      "foundall" => -> { CrymbleUIHost::HandleCalls.write_all(w, [4_u32, 7_u32]) },
      # the span question: lens 2, span def 0, the 1 x 2 cells from (16, 32)
      "spansask" => -> { CrymbleUIHost::Host.span_question(w, 2_u32, 0_u32, 16, 32, 1, 2) },
      # the adapter question: lens 2, def 6 (cell_get_name), row 3, column 1
      "adapterask" => -> {
        a = CrymbleUIHost::Writer.new
        CrymbleUIHost::GridValue.write(a, 3)
        CrymbleUIHost::GridValue.write(a, 1)
        CrymbleUIHost::GridAdapter::ANSWER_DEFS[6].should eq("cell_get_name")
        CrymbleUIHost::Host.adapter_question(w, 2_u32, 6_u32, a.to_slice)
      },
    }
    # the forms the host READS (the crate writes them): each sample's bytes as the host reads them
    reads = {
      # a custom widget labelled by its type's name: the name crosses with the app's first of its kind, and the host
      # keeps it for the kind; a later one names the kind alone
      "foreignname"  => ->(r : CrymbleUIHost::Reader) { foreign_read(r) == {3_u32, "Ten", Bytes[9]} },
      "foreignknown" => ->(r : CrymbleUIHost::Reader) { foreign_read(r) == {3_u32, "Ten", Bytes[9]} },
      "cellanswer" => ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::CellOrigin.read_head(r) == 5 },
      "handle"     => ->(r : CrymbleUIHost::Reader) { r.u8 == CrymbleUIHost::HANDLE },
      # the streams' markers
      "endargs" => ->(r : CrymbleUIHost::Reader) { r.u8 == CrymbleUIHost::END_ARGS },
      "end"     => ->(r : CrymbleUIHost::Reader) { r.u16 == CrymbleUIHost::END_CHILDREN },
      "writes"  => ->(r : CrymbleUIHost::Reader) { r.u16 == CrymbleUIHost::WRITES },
      "binds"   => ->(r : CrymbleUIHost::Reader) { r.u16 == CrymbleUIHost::BINDS },
      # a binding's place in its build, as `check_bound` reads it
      "bind" => ->(r : CrymbleUIHost::Reader) { r.u32 == 2 },
      "handlecall" => ->(r : CrymbleUIHost::Reader) { CrymbleUIHost::HandleCalls.read_head(r) == {3, 2, 5} },
      # a drag of a widget in a build: the build's handle (build 3, handle 2)
      "dragmade" => ->(r : CrymbleUIHost::Reader) { r.u8 == 2 && r.u32 == 3 && r.u32 == 2 },
      # the slot at which the host asks the window's background
      "background" => ->(r : CrymbleUIHost::Reader) { r.u32 == CrymbleUIHost::Host::BACKGROUND },
      # the slot at which the host asks a tile of a matrix's spans
      "spans" => ->(r : CrymbleUIHost::Reader) { r.u32 == CrymbleUIHost::Host::SPANS },
      # a span answer of the 1 x 2 cells from (16, 32) of a 40 x 40 matrix: (16, 32) spans (16, 32)-(17, 32), (16, 33)
      # is its default's; and one of none
      "spansanswer" => ->(r : CrymbleUIHost::Reader) {
        b = Slice(Int32).new(1024)
        CrymbleUIHost::Spans.read(r, b, 16, 32, 1, 2, 40, 40) && b[0, 8].to_a == [16, 32, 17, 32, -1, 0, 0, 0]
      },
      "spansnone" => ->(r : CrymbleUIHost::Reader) { !CrymbleUIHost::Spans.read(r, Slice(Int32).new(1024), 0, 0, 16, 16, 40, 40) },
      # the slot at which the host asks a matrix adapter def; an answer of "B2", one of none (the grid's type does not
      # write the def), one handed on (another grid's default answered the question)
      "adapter"       => ->(r : CrymbleUIHost::Reader) { r.u32 == CrymbleUIHost::Host::ADAPTER },
      "adapteranswer" => ->(r : CrymbleUIHost::Reader) { r.u8 == 1 && CrymbleUIHost::GridValue.read(r, String) == "B2" },
      "adapternone"   => ->(r : CrymbleUIHost::Reader) { r.u8 == 0 },
      "adapterhanded" => ->(r : CrymbleUIHost::Reader) { r.u8 == 2 },
      # an announcement: build 3, handle 2, announcement 0 (invalidate_cell!), row 5, column 1
      "announce" => ->(r : CrymbleUIHost::Reader) {
        CrymbleUIHost::HandleCalls.read_head(r) == {3, 2, 0} && CrymbleUIHost::GridAdapter::ANNOUNCE_DEFS[0] == "invalidate_cell!" &&
          r.i32 == 5 && r.i32 == 1
      },
    }
    lines[1..].each do |l|
      form, hex = l.split(' ', 3)
      next if hex == "-"
      if read = reads[form]?
        # a form the host READS (the crate writes it): the sample's meaning (the line's text) as the host reads it
        r = CrymbleUIHost::Reader.new(hex.hexbytes, RegistrySide.new.tap(&.held = 4_u32)) # the samples' kind is 3
        unless read.call(r) && r.done?
          fail "the host reads wire.samples' `#{form}` bytes #{hex} otherwise than as #{l.split(' ', 3)[2]?}: a payload " \
               "that changes is a new wire revision - raise WIRE_REVISION, rerun the dump into vocab.txt, and record " \
               "the new revision and bytes in wire.samples"
        end
        next
      end
      write = samples[form]? || fail("wire.samples has a form the host spec has no sample of: #{form}")
      w.clear
      write.call
      unless (got = w.to_slice.hexstring) == hex
        fail "the wire's bytes of `#{form}` are #{got} in the host, wire.samples has #{hex} under revision " \
             "#{CrymbleUIHost::WIRE_REVISION}: bytes that change are a new wire revision - raise WIRE_REVISION, rerun the dump " \
             "into vocab.txt, and record the new revision and bytes in wire.samples"
      end
    end
  end
end
