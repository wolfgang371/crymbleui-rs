# The wire between a foreign builder and crymbleui: a value read and written by its declared Crystal type alone,
# little-endian, no schema and no tags (docs/dump_format.md, "The wire"; both sides read the same dump). A value struct
# crosses through its wire constructor, which the derivation picks (derive.cr writes `read_struct`, `write_struct`,
# `check_struct` for each); every other kind is this file's.
#
#   String           u32 length + UTF-8          Time::Span   i64 nanoseconds
#   Int32 / UInt8    4 / 1                       an enum      i32 member value
#   Float64 / Bool   8 / 1 (0 or 1)              T?           u8 0, or u8 1 + T
#   Array(T)         u32 count + each T          a struct     its wire constructor's fields in order
#   Bytes            u32 length + the bytes
#   ForeignData      u32 kind + its label + u32 length + the data (a custom widget's, written and read by the foreign
#                    side alone). The label: u8 0 (none), 1 + a String (the widget's), 2 + a String (its kind's name,
#                    which the host keeps for the kind once the stream is accepted), or 3 (its kind's name, sent
#                    before); the host writes 0 or 1. A kind the foreign side's registry does not hold is refused
#   ForeignDecoration u32 kind (its background's paint; kind + 1 its foreground's) + u32 length + the data (a
#                    decorated container's, written and read by the foreign side alone)
#   GridLens         u32 lens slot (a matrix's data, the foreign side's own table of the build)
#   Set(T)           u32 count + each member once (refused: one read twice)
#   DragData         u8 0 + its text (a TextDragData), or u8 1 + its data_type (String) + its display_text (String?) +
#                    u32 length + the foreign side's bytes (ForeignDragData's; none for any other DragData), or u8 2: a
#                    WidgetDragData, its widget by handle - u32 generation + u32 index - and, written by the host, its
#                    data_type (String) and display_text (String?) after them (WidgetDrags)
#   Timer            u32: the handle the running app keeps it under (the host's own, not crymbleui's id: Calls answers
#                    and reads it; `App#every`'s answer, `Timer#cancel`'s receiver)
#   ThemeName        i32: its place in crymbleui's theme registry (`Theme.available`; refused past it), read only
#   user data        nothing: crymbleui's `Widget#user_data` is the foreign side's own; its slot is refused (its element
#                    closes with the handle slot instead)
#
# Every read is bounds-checked and every value range-checked (a Bool other than 0/1, a nil tag other than 0/1, an
# enum value no member has, invalid UTF-8, a count the remaining bytes cannot hold): a stream that does not decode is
# a Refusal naming the byte where it failed, never a crash. Every entry point checks a whole stream before it reads
# it (replay.cr), so reading does not repeat the costly checks (UTF-8, enum membership).
module CrymbleUIHost
  # A stream or a call the vocabulary refuses: its message names what and where
  class Refusal < Exception
  end

  # What the drag kind's widget form (tag 2: crymbleui's `WidgetDragData`) names its widget against: the handles of
  # the build a stream writes (the foreign side's), the live table a widget crossing back enters (GenApp). A reader or
  # writer without one refuses the form: only a build's stream and an action's payload carry it
  module WidgetDrags
    # The check pass: refuse unless (`generation`, `index`) is a handle the stream being checked made before
    abstract def check_dragged(r : Reader, generation : UInt32, index : UInt32) : Nil
    # The read pass: the widget of the build's handle `index`
    abstract def dragged(index : UInt32) : CrymbleUI::Widget
    # Toward the foreign side: `w`'s handle, its place in the live table under the live generation
    abstract def drag_handle(w : CrymbleUI::Widget) : {UInt32, UInt32}
  end

  class Reader
    # what a widget drag in the stream names its widget against (nil: the stream carries none)
    property drags : WidgetDrags? = nil
    getter pos = 0
    # the action slots read since the reader was reset (`slot`): a cell's, which its answer's id must agree with
    getter slots = 0
    # the custom widget kinds whose name this stream sent (the check pass: a later widget of the kind may name it by
    # the kind alone; the host keeps the name only once the stream is accepted, when it is read). Nil until one is
    @named : Array(UInt32)?

    # `foreign`: the foreign side whose stream this is, asked how many custom widget kinds its registry holds when the
    # stream holds a kind past those it told (nil: a stream of no foreign side, which places no custom widget)
    def initialize(@bytes : Bytes, @foreign : Foreign? = nil)
    end

    # How many custom widget kinds the foreign side of this stream numbers now (0: none, or no foreign side)
    def kinds : UInt32
      @foreign.try(&.kinds) || 0_u32
    end

    # Read `bytes` from their start (a reader kept for many inputs)
    def reset(@bytes : Bytes) : self
      @pos = @slots = 0
      @named = nil
      self
    end

    # The check pass met kind `kind`'s name in this stream
    def named(kind : UInt32) : Nil
      (@named ||= [] of UInt32) << kind
    end

    # Whether this stream sent kind `kind`'s name before (the check pass)
    def named?(kind : UInt32) : Bool
      @named.try(&.includes?(kind)) || false
    end

    def done? : Bool
      @pos >= @bytes.size
    end

    # On from byte `pos` (a place the check pass read before: a binding's value)
    def seek(@pos : Int32) : self
      self
    end

    def remaining : Int32
      @bytes.size - @pos
    end

    def refuse(what : String) : NoReturn
      raise Refusal.new("#{what} (at byte #{@pos} of #{@bytes.size})")
    end

    private def take(n : Int32, what : String) : Bytes
      refuse("truncated: #{what} needs #{n} bytes, #{remaining} left") if n > remaining
      s = @bytes[@pos, n]
      @pos += n
      s
    end

    def u8 : UInt8
      take(1, "u8")[0]
    end

    def u16 : UInt16
      IO::ByteFormat::LittleEndian.decode(UInt16, take(2, "u16"))
    end

    def u32 : UInt32
      IO::ByteFormat::LittleEndian.decode(UInt32, take(4, "u32"))
    end

    # An action's slot (a `cb` value), counted
    def slot : UInt32
      @slots += 1
      u32
    end

    def i32 : Int32
      IO::ByteFormat::LittleEndian.decode(Int32, take(4, "i32"))
    end

    def i64 : Int64
      IO::ByteFormat::LittleEndian.decode(Int64, take(8, "i64"))
    end

    def f64 : Float64
      IO::ByteFormat::LittleEndian.decode(Float64, take(8, "f64"))
    end

    def bool : Bool
      case b = u8
      when 0_u8 then false
      when 1_u8 then true
      else           refuse("a Bool is 0 or 1, not #{b}")
      end
    end

    # A nil tag: false for nil, true when a value follows
    def present? : Bool
      case b = u8
      when 0_u8 then false
      when 1_u8 then true
      else           refuse("a nil tag is 0 or 1, not #{b}")
      end
    end

    # A count of items each at least `min_bytes` long: refused when the rest of the stream cannot hold them
    def count(min_bytes : Int32 = 1) : Int32
      n = u32
      refuse("a count of #{n} cannot fit in the #{remaining} bytes left") if n.to_u64 * min_bytes > remaining
      n.to_i32
    end

    def str : String
      String.new(take(u32_size, "a string"))
    end

    # u32 length, then that many bytes (borrowed from the stream)
    def bytes : Bytes
      n = u32
      refuse("truncated: #{n} bytes of data, #{remaining} left") if n > remaining
      take(n.to_i32, "data")
    end

    # The bytes read since position `at` (a value the check pass must compare: a set's member)
    def since(at : Int32) : Bytes
      @bytes[at, @pos - at]
    end

    # A string checked for UTF-8 (the check pass, where it keeps one)
    def checked_str : String
      at = @pos
      skip_str
      String.new(@bytes[at + 4, @pos - at - 4])
    end

    # A string's bytes checked for UTF-8 without making the string (the check pass)
    def skip_str : Nil
      at = @pos
      s = take(u32_size, "a string")
      refuse("a string is not UTF-8 (it starts at byte #{at})") unless Reader.utf8?(s)
    end

    private def u32_size : Int32
      n = u32
      refuse("truncated: a string of #{n} bytes, #{remaining} left") if n > remaining
      n.to_i32
    end

    # Whether `s` is well-formed UTF-8 (RFC 3629: no overlongs, no surrogates, at most U+10FFFF)
    def self.utf8?(s : Bytes) : Bool
      i = 0
      while i < s.size
        b = s[i]
        if b < 0x80
          i += 1
          next
        end
        n, lo, hi = if b >= 0xC2 && b <= 0xDF
                      {1, 0x80, 0xBF}
                    elsif b == 0xE0
                      {2, 0xA0, 0xBF}
                    elsif b == 0xED
                      {2, 0x80, 0x9F}
                    elsif b >= 0xE1 && b <= 0xEF
                      {2, 0x80, 0xBF}
                    elsif b == 0xF0
                      {3, 0x90, 0xBF}
                    elsif b == 0xF4
                      {3, 0x80, 0x8F}
                    elsif b >= 0xF1 && b <= 0xF3
                      {3, 0x80, 0xBF}
                    else
                      return false
                    end
        return false if i + n >= s.size
        c = s[i + 1]
        return false if c < lo || c > hi
        (2..n).each { |k| return false unless 0x80 <= s[i + k] <= 0xBF }
        i += n + 1
      end
      true
    end
  end

  class Writer
    getter io = IO::Memory.new
    # what a widget drag written names its widget by (nil: none may be written)
    property drags : WidgetDrags? = nil

    def u8(v : UInt8) : Nil
      @io.write_byte(v)
    end

    def u16(v : UInt16) : Nil
      @io.write_bytes(v, IO::ByteFormat::LittleEndian)
    end

    def u32(v : UInt32) : Nil
      @io.write_bytes(v, IO::ByteFormat::LittleEndian)
    end

    def i32(v : Int32) : Nil
      @io.write_bytes(v, IO::ByteFormat::LittleEndian)
    end

    def i64(v : Int64) : Nil
      @io.write_bytes(v, IO::ByteFormat::LittleEndian)
    end

    def f64(v : Float64) : Nil
      @io.write_bytes(v, IO::ByteFormat::LittleEndian)
    end

    def bool(v : Bool) : Nil
      u8(v ? 1_u8 : 0_u8)
    end

    def str(v : String) : Nil
      u32(v.bytesize.to_u32)
      @io.write(v.to_slice)
    end

    def bytes(v : Bytes) : Nil
      u32(v.size.to_u32)
      @io.write(v)
    end

    def to_slice : Bytes
      @io.to_slice
    end

    def clear : Nil
      @io.clear
    end
  end

  module Wire
    # The names of the foreign side's custom widget kinds, indexed by kind: each crosses once (the label tag 2), kept
    # here when its stream is read (a stream is read only once its check accepted it whole), and names every later
    # widget of its kind (tag 3). The foreign side numbers its kinds once for the process (on the GUI thread), so the
    # table is the process's; a name sent again for a kind replaces its name
    @@kind_names = [] of String?
    # how many kinds the foreign side's registry held when it was last asked: it numbers them 0, 1, .. at first use and
    # never gives one back, so the count only grows. What bounds the table (a name is kept only for a kind below it)
    @@kinds = 0_u32
    # The most kinds the host keeps names for: the count is the foreign side's word, and a wrong one (a foreign side's
    # bug) must not make the table of names, indexed by kind, gigabytes long. A real registry is far below it (each
    # kind is a type of the foreign program)
    MAX_KINDS = 65_536_u32

    # How many kinds the foreign side's registry held when last asked
    def self.kinds_known : UInt32
      @@kinds
    end

    # The name kind `kind` crossed with, if it did
    def self.kind_name(kind : UInt32) : String?
      @@kind_names.to_unsafe[kind] if kind < @@kind_names.size
    end

    # Kinds `kind` to `kind + span - 1` (a decoration's two), met by the check pass at or past the count last told: the
    # foreign side is asked its count again (a build that first used kinds and never reached the host, one that
    # panicked, loses none); one at or past it is refused, naming it
    def self.see(r : Reader, kind : UInt32, span = 1_u32) : Nil
      n = r.kinds
      r.refuse("the foreign side's registry holds #{n} custom widget kinds: more than the #{MAX_KINDS} the host keeps names for") if n > MAX_KINDS
      if kind.to_u64 + span > n
        r.refuse("custom widget kind #{kind.to_u64 + span - 1} is not in the foreign side's registry, which holds #{n} kinds (numbered from 0, in the order it first uses them)")
      end
      @@kinds = n if n > @@kinds
    end

    # Kind `kind` named `name` (its stream is read: accepted)
    def self.name_kind(kind : UInt32, name : String) : Nil
      names = @@kind_names
      (kind + 1 - names.size).times { names << nil } if names.size <= kind
      names[kind] = name
    end
  end

  # Why crymbleui's user data (`Widget#user_data`, the `userdata` kind) never decodes: the foreign side keeps it, and an
  # element given some closes with the handle slot instead (Crystal makes no Symbol from a string at run time)
  USER_DATA = "user_data crosses as its element's handle slot (0xFD), never by its own slot: an element's user data is " \
              "the foreign side's own, and its widget a handle of the build"

  # A value by its wire type `T`: one type, or one and Nil (the derivation hands over the declared type without the
  # members it drops, `Color | ThemeColorRef | Nil` as `Color?`).
  module Wire
    def self.read(r : Reader, t : T.class) forall T
      {% begin %}
        {% members = T.union? ? T.union_types.reject { |x| x == ::Nil } : [T] %}
        {% if members.size == 1 && members[0] == ::CrymbleUI::Widget.methods.find { |m| m.name == "user_data" && m.args.empty? }.return_type.resolve %}
          raise Refusal.new(USER_DATA) # the check pass refused it
        {% elsif T.union? %}
          {% raise "wire: #{T} is no wire type (one type, or one and Nil)" unless members.size == 1 && T.nilable? %}
          r.present? ? read(r, {{members[0]}}) : nil
        {% elsif T == ::String %}
          r.str
        {% elsif T == ::Int32 %}
          r.i32
        {% elsif T == ::UInt8 %}
          r.u8
        {% elsif T == ::Float64 %}
          r.f64
        {% elsif T == ::Bool %}
          r.bool
        {% elsif T == ::Time::Span %}
          Time::Span.new(nanoseconds: r.i64)
        {% elsif T == ::Bytes %}
          r.bytes.dup # the stream is borrowed; a value keeps its bytes
        {% elsif T == ::CrymbleUIHost::ForeignData %}
          kind = r.u32
          tag = r.u8 # the check pass refused any other tag, and a tag 3 of a kind never named
          label = if tag == 0_u8
                    nil
                  elsif tag == 3_u8
                    @@kind_names.to_unsafe[kind]
                  elsif tag == 1_u8
                    r.str
                  else
                    name_kind(kind, n = r.str) # the stream is accepted: its kind's name is kept
                    n
                  end
          ForeignData.new(kind, r.bytes.dup, label) # the stream is borrowed; a widget keeps its data
        {% elsif T == ::CrymbleUIHost::ForeignDecoration %}
          ForeignDecoration.new(r.u32, r.bytes.dup) # the stream is borrowed; a decorated container keeps its data
        {% elsif T == ::CrymbleUIHost::GridLens %}
          GridLens.new(r.u32)
        {% elsif T <= ::CrymbleUI::DragData %}
          case r.u8 # the check pass refused any other tag, and a widget drag where the stream has no WidgetDrags
          when 0_u8 then ::CrymbleUI::TextDragData.new(r.str)
          when 2_u8
            r.u32 # its generation: the stream's build, checked
            ::CrymbleUI::WidgetDragData.new(r.drags.not_nil!.dragged(r.u32))
          else
            data_type = r.str
            text = r.present? ? r.str : nil
            ForeignDragData.new(data_type, text, r.bytes.dup) # the stream is borrowed; a drag keeps its data
          end
        {% elsif T == ::CrymbleUIHost::ThemeName %}
          ThemeName.new(ThemeName.names[r.i32]) # the check pass refused a place past the registry's
        {% elsif T < ::Enum %}
          T.from_value(r.i32)
        {% elsif T.name(generic_args: false) == "Array" %}
          Array({{T.type_vars[0]}}).new(r.count) { read(r, {{T.type_vars[0]}}) }
        {% elsif T.name(generic_args: false) == "Set" %}
          n = r.count
          Set({{T.type_vars[0]}}).new(n).tap { |s| n.times { s << read(r, {{T.type_vars[0]}}) } }
        {% else %}
          read_struct(r, T)
        {% end %}
      {% end %}
    end

    # The check pass: reads past a value of type T, refusing what `read` would misread, building nothing
    def self.check(r : Reader, t : T.class) : Nil forall T
      {% begin %}
        {% members = T.union? ? T.union_types.reject { |x| x == ::Nil } : [T] %}
        {% if members.size == 1 && members[0] == ::CrymbleUI::Widget.methods.find { |m| m.name == "user_data" && m.args.empty? }.return_type.resolve %}
          r.refuse(USER_DATA)
        {% elsif T.union? %}
          {% raise "wire: #{T} is no wire type (one type, or one and Nil)" unless members.size == 1 && T.nilable? %}
          check(r, {{members[0]}}) if r.present?
        {% elsif T == ::String %}
          r.skip_str
        {% elsif T == ::Int32 %}
          r.i32
        {% elsif T == ::UInt8 %}
          r.u8
        {% elsif T == ::Float64 %}
          r.f64
        {% elsif T == ::Bool %}
          r.bool
        {% elsif T == ::Time::Span %}
          r.i64
        {% elsif T == ::Bytes %}
          r.bytes
        {% elsif T == ::CrymbleUIHost::ForeignData %}
          kind = r.u32
          tag = r.u8
          if tag == 3_u8 # the kind named before: no other check (its name bounds it)
            r.refuse("a custom widget named by its kind's name, which was never sent for kind #{kind}") unless kind_name(kind) || r.named?(kind)
          elsif tag <= 2_u8
            see(r, kind) if kind >= @@kinds
            if tag == 1_u8
              r.skip_str
            elsif tag == 2_u8
              r.skip_str
              r.named(kind)
            end
          else
            r.refuse("a custom widget's label tag is 0 to 3, not #{tag}")
          end
          r.bytes
        {% elsif T == ::CrymbleUIHost::ForeignDecoration %}
          kind = r.u32
          see(r, kind, 2_u32) if kind.to_u64 + 2 > @@kinds # its background's and its foreground's
          r.bytes
        {% elsif T == ::CrymbleUIHost::GridLens || T == ::CrymbleUI::Timer %}
          r.u32
        {% elsif T <= ::CrymbleUI::DragData %}
          case tag = r.u8
          when 0_u8 then r.skip_str
          when 1_u8
            r.skip_str
            r.skip_str if r.present?
            r.bytes
          when 2_u8
            drags = r.drags || r.refuse("a drag of a widget outside a build's stream (a matrix's cell, a call): it names its widget by a handle of the build")
            drags.check_dragged(r, r.u32, r.u32)
          else r.refuse("a drag's tag is 0 (a text), 1 or 2 (a widget), not #{tag}")
          end
        {% elsif T == ::CrymbleUIHost::ThemeName %}
          v = r.i32
          names = ThemeName.names
          r.refuse("#{v} is no ThemeName (#{names.map_with_index { |n, i| "#{n}=#{i}" }.join(", ")})") unless 0 <= v < names.size
        {% elsif T < ::Enum %}
          v = r.i32
          T.from_value?(v) || r.refuse("#{v} is no {{T}} (#{T.values.join(", ") { |m| "#{m}=#{m.value}" }})")
        {% elsif T.name(generic_args: false) == "Array" %}
          r.count.times { check(r, {{T.type_vars[0]}}) }
        {% elsif T.name(generic_args: false) == "Set" %}
          seen = Set({{T.type_vars[0]}}).new
          r.count.times do |i|
            at = r.pos
            check(r, {{T.type_vars[0]}})
            unless seen.add?(read(Reader.new(r.since(at)), {{T.type_vars[0]}}))
              r.refuse("a set's member at position #{i} (from 0) is one it holds already: the bytes are not a set")
            end
          end
        {% else %}
          check_struct(r, T)
        {% end %}
        nil
      {% end %}
    end

    def self.write(w : Writer, v, t : T.class) : Nil forall T
      {% begin %}
        {% members = T.union? ? T.union_types.reject { |x| x == ::Nil } : [T] %}
        {% if T.union? %}
          {% raise "wire: #{T} is no wire type (one type, or one and Nil)" unless members.size == 1 && T.nilable? %}
          if v.nil?
            w.u8(0_u8)
          else
            w.u8(1_u8)
            write(w, v.as({{members[0]}}), {{members[0]}})
          end
        {% elsif T == ::String %}
          w.str(v.as(String))
        {% elsif T == ::Int32 %}
          w.i32(v.as(Int32))
        {% elsif T == ::UInt8 %}
          w.u8(v.as(UInt8))
        {% elsif T == ::Float64 %}
          w.f64(v.as(Float64))
        {% elsif T == ::Bool %}
          w.bool(v.as(Bool))
        {% elsif T == ::Time::Span %}
          s = v.as(Time::Span)
          # whole seconds and the nanoseconds part share a sign; beyond about 292 years Int64 overflows: refused
          n = s.to_i.to_i64 * 1_000_000_000_i64 + s.nanoseconds rescue raise Refusal.new("wire: #{s} does not fit in i64 nanoseconds")
          w.i64(n)
        {% elsif T == ::Bytes %}
          w.bytes(v.as(Bytes))
        {% elsif T == ::CrymbleUIHost::ForeignData %}
          d = v.as(ForeignData)
          w.u32(d.kind)
          write(w, d.label, String?)
          w.bytes(d.data)
        {% elsif T == ::CrymbleUIHost::ForeignDecoration %}
          d = v.as(ForeignDecoration)
          w.u32(d.kind)
          w.bytes(d.data)
        {% elsif T == ::CrymbleUIHost::GridLens %}
          w.u32(v.as(GridLens).lens)
        {% elsif T <= ::CrymbleUI::DragData %}
          if (t = v.as(::CrymbleUI::DragData)).is_a?(::CrymbleUI::TextDragData)
            w.u8(0_u8)
            w.str(t.text)
          elsif t.is_a?(::CrymbleUI::WidgetDragData)
            generation, index = (w.drags || raise Refusal.new("a drag of a widget where no handle can name it")).drag_handle(t.widget)
            w.u8(2_u8)
            w.u32(generation)
            w.u32(index)
            w.str(t.data_type)
            write(w, t.display_text, String?)
          else
            w.u8(1_u8)
            w.str(t.data_type)
            write(w, t.display_text, String?)
            w.bytes(t.is_a?(ForeignDragData) ? t.data : Bytes.empty)
          end
        {% elsif T < ::Enum %}
          w.i32(v.as(T).value.to_i32)
        {% elsif T.name(generic_args: false) == "Array" %}
          a = v.as(T)
          w.u32(a.size.to_u32)
          a.each { |x| write(w, x, {{T.type_vars[0]}}) }
        {% elsif T.name(generic_args: false) == "Set" %}
          a = v.as(T)
          w.u32(a.size.to_u32)
          a.each { |x| write(w, x, {{T.type_vars[0]}}) }
        {% else %}
          write_struct(w, v.as(T))
        {% end %}
      {% end %}
    end
  end
end
