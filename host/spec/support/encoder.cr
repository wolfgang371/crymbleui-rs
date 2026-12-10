require "./answers"

# A build encoder written from the dump's TEXT, as the Rust generator writes one (docs/dump_format.md): it parses
# `Vocabulary.dump`, picks an overload by the arguments given (the overload rule's case 1: the first whose required
# parameters are all given, whose parameters include every one given, and whose block is the one given), and writes
# every value by the kind its line states. Nothing in it reads derive.cr's macros: a spec that replays what it writes
# checks the dump, the stream format and the replay against each other.
module Enc
  alias V = String | Int32 | Float64 | Bool | UInt8 | Time::Span | Nil | Array(V) | Proc(Nil) | Bytes

  record Param, name : String, kind : String, req : Bool, default : String
  record Op, set : String, op : Int32, name : String, block : String, ret : String, params : Array(Param),
    offered : Bool, reason : String do
    def slot(name : String) : Int32
      params.index(&.name.== name) || raise "#{self.name} (op #{op}) has no parameter #{name}"
    end
  end

  class Dump
    getter ops = [] of Op
    getter structs = {} of String => Array({String, String})
    getter enums = {} of String => Array({String, Int32})
    # the widget classes (name, parent) and their properties (class, name, setter kind, getter kind), each numbered by
    # its place among the dump's `class` / `prop` lines
    getter classes = [] of {String, String}
    getter props = [] of {Int32, String, String, String?}

    def initialize(text : String)
      text.each_line do |line|
        w = line.split(' ', remove_empty: true)
        next if w.empty? || w[0] == "#"
        next if w[0] == "skip" && line.starts_with?(' ') # a class's setter that is no property
        next if w[0] == "skip" && w[1] == "compose" && !w[2][0].ascii_number? # a block builder that is not composable
        next if w[0] == "skip" && w[1] == "grid" # an adapter def not offered
        case w[0]
        when "struct"
          @structs[w[1]] = w[2..].map { |f| n, k = f.split(':', 2); {n, k.split('=')[0]} }
        when "enum", "flags"
          @enums[w[1]] = w[2..].map { |m| n, v = m.split('='); {n, v.to_i} }
        when "call", "skip"
          reason = w[0] == "skip" ? w[6..].join(' ') : ""
          @ops << Op.new(w[1], w[2].to_i, w[3], w[4], w[5], [] of Param, w[0] == "call", reason)
        when "arg"
          @ops.last.params << Param.new(w[1], w[2], w[3] == "req", w[4..].join(' '))
        when "omit"
          @ops.last.params << Param.new(w[1], "!", w[3] == "req", "")
        when "const"
        when "oneway" # a struct that crosses toward the foreign side only: the encoder reads it as any struct
        when "class"
          @classes << {w[1], w[2]}
        when "prop"
          @props << {@classes.size - 1, w[1], w[2], w[3]?}
        when "version" # the crymbleui linked: nothing the encoder writes
        when "wire" # the wire's revision: the encoder writes the bytes of derive.cr's WIRE_REVISION
          raise "dump: wire revision #{w[1]}, the specs' encoder writes #{CrymbleUIHost::WIRE_REVISION}" unless w[1] == CrymbleUIHost::WIRE_REVISION.to_s
        when "callbacks" # the callbacks the host reads: no op of the encoder's
        when "grid" # a def of the matrices' adapter: answered by the foreign grid, no op of the encoder's
        else raise "dump: unknown line #{line.inspect}"
        end
      end
    end

    def op(set : String, name : String) : Array(Op)
      @ops.select { |o| o.set == set && o.name == name && o.offered }
    end

    # A class's number
    def class_of(name : String) : Int32
      @classes.index(&.[0].== name) || raise "dump: no class #{name}"
    end

    # The number of property `name` of class `cls` (its own, or an ancestor's)
    def prop(cls : String, name : String) : Int32
      c = cls
      loop do
        ci = class_of(c)
        @props.each_with_index { |q, i| return i if q[0] == ci && q[1] == name }
        c = @classes[ci][1]
        raise "dump: #{cls} has no property #{name}" if c == "-"
      end
    end
  end

  class_getter dump : Dump { Dump.new(CrymbleUIHost::Vocabulary.dump) }

  # One build being written, with its handler table (slot -> what the action does with its payload)
  class Ui
    getter w = CrymbleUIHost::Writer.new
    getter handlers = [] of Proc(CrymbleUIHost::Reader, Nil)
    # the writes through the build's handles (after u16 0xFFFF, behind the bindings' values)
    @writes = CrymbleUIHost::Writer.new
    # the bindings the build placed, in place order: each value's kind and value (u16 0xFFFE, their count, the values)
    getter bind_kinds = [] of String
    @bind_values = [] of V

    def initialize(@dump : Dump = Enc.dump)
    end

    # The build as the crate sends it: the elements, then - when it placed bindings - u16 0xFFFE, their count and their
    # values, then - when it wrote through its handles - u16 0xFFFF and the writes (docs/dump_format.md, "A build")
    def bytes : Bytes
      return @w.to_slice if @bind_kinds.empty? && @writes.to_slice.empty?
      all = CrymbleUIHost::Writer.new
      all.io.write(@w.to_slice)
      unless @bind_kinds.empty?
        all.u16(0xFFFE_u16)
        all.u32(@bind_kinds.size.to_u32)
        values = Ui.new(@dump)
        @bind_kinds.each_with_index { |k, i| values.put(k, @bind_values[i]) }
        all.io.write(values.w.to_slice)
      end
      all.io.write(@writes.to_slice) unless @writes.to_slice.empty?
      all.to_slice
    end

    # A binding placed by the build (its value of `kind`, the bare value kind: `str`, `bool`, `i32`): its place, which an
    # element's `bind` argument names
    def bound(kind : String, value : V) : Int32
      @bind_kinds << kind
      @bind_values << value
      @bind_kinds.size - 1
    end

    # Writes with another dump's ops inside the block (a spec's own vocabulary inside crymbleui's window)
    def using(dump : Dump, &) : Nil
      old = @dump
      @dump = dump
      begin
        yield
      ensure
        @dump = old
      end
    end

    def handler(&block : CrymbleUIHost::Reader -> Nil) : Int32
      @handlers << block
      @handlers.size - 1
    end

    # An element by name: the covering overload of rule 1, then `write`
    def el(name : String, args = {} of String => V, action : Int32? = nil, value : V = nil, &children : -> Nil) : Nil
      write(pick(name, args, action, true), args, action, value) { children.call }
    end

    def el(name : String, args = {} of String => V, action : Int32? = nil, value : V = nil, handle : Bool = false) : Nil
      write(pick(name, args, action, false), args, action, value, handle) { }
    end

    # A composite (the `compose` set): the twin of a container builder, its name first among `args` (`named`)
    def compose(name : String, args = {} of String => V, &children : -> Nil) : Nil
      write(pick(name, args, nil, true, "compose"), args, nil, nil) { children.call }
    end

    # A write through the build's handle `index` (the handles' order: as their elements close) of property `name` of
    # class `cls`, after the build's root and its statements; the first after u16 0xFFFF (docs/dump_format.md, "Handles")
    def write_prop(index : Int32, cls : String, name : String, v : V) : Nil
      @writes.u16(0xFFFF_u16) if @writes.to_slice.empty?
      p = @dump.prop(cls, name)
      @writes.u32(index.to_u32)
      @writes.u32(p.to_u32)
      w = @w
      @w = @writes
      begin
        put(@dump.props[p][2], v)
      ensure
        @w = w
      end
    end

    def pick(name : String, args, action : Int32?, children : Bool, set : String = "element") : Op
      cands = @dump.op(set, name)
      found = cands.find do |o|
        o.params.all? { |p| !p.req || args.has_key?(p.name) } &&
          args.keys.all? { |k| o.params.any? { |p| p.name == k && p.kind != "!" } } &&
          (action ? o.block.starts_with?("cb(") : !o.block.starts_with?("cb(")) &&
          (children ? (o.block == "children" || o.block.starts_with?("ret:")) : true)
      end
      found || raise "encoder: no #{name} overload covers #{args.keys} (action: #{!!action}, children: #{children})"
    end

    # Op `o` with `args`: required ones in order, the rest as setters, the block's slot as the last setter, then the
    # children the block writes (always, for a children block: the END marker at least) or the block's value
    def write(o : Op, args, action : Int32?, value : V, handle : Bool = false, & : -> Nil) : Nil
      @w.u16(o.op.to_u16) unless o.set == "call" || o.set == "query" || o.set == "command" || o.set == "method"
      o.params.each { |p| put(p.kind, args[p.name]) if p.req }
      o.params.each_with_index do |p, j|
        next if p.req || !args.has_key?(p.name)
        if p.kind == "userdata" # as the crate writes it: the handle slot; the pairs are the foreign side's own
          handle = true
          next
        end
        @w.u8(j.to_u8)
        put(p.kind, args[p.name])
      end
      if action
        @w.u8(o.params.size.to_u8)
        @w.u32(action.to_u32!)
      end
      @w.u8(0xFD_u8) if handle
      @w.u8(0xFF_u8)
      if o.block == "children"
        yield
        @w.u16(0xFFFF_u16)
      elsif o.block.starts_with?("ret:")
        put(o.block[4..], value)
      end
    end

    def put(kind : String, v : V) : Nil
      v = v.as(V) # one instantiation, whatever the caller's static type
      k = kind.split('~')[0]
      if k.starts_with?("opt:")
        if v.nil?
          @w.u8(0_u8)
        else
          @w.u8(1_u8)
          put(k[4..], v)
        end
      elsif k.starts_with?("arr:") || k.starts_with?("set:") # a set: its members, as an array
        a = v.as(Array(V))
        @w.u32(a.size.to_u32)
        a.each { |x| put(k[4..], x) }
      elsif k.starts_with?("enum:") || k == "i32"
        @w.i32(v.as(Int32))
      elsif k.starts_with?("struct:")
        fields = @dump.structs[k[7..]]
        vals = v.as(Array(V))
        raise "encoder: #{k} takes #{fields.size} fields, not #{vals.size}" unless vals.size == fields.size
        fields.zip(vals) { |(_, fk), x| put(fk, x) }
      elsif k.starts_with?("cb(") || k.starts_with?("fn(") || k.starts_with?("bind:") # a slot, or a binding's place
        @w.u32(v.as(Int32).to_u32!)
      else
        case k
        when "str"  then @w.str(v.as(String))
        when "u8"   then @w.u8(v.is_a?(UInt8) ? v : v.as(Int32).to_u8)
        when "bool" then @w.u8(v.as(Bool) ? 1_u8 : 0_u8)
        when "f64"  then @w.f64(v.is_a?(Int32) ? v.to_f64 : v.as(Float64))
        when "span" then @w.i64(v.as(Time::Span).total_nanoseconds.to_i64)
        when "bytes" then @w.bytes(v.as(Bytes))
        when "el"   then v.as(Proc(Nil)).call
        when "grid", "timer" then @w.u32(v.as(Int32).to_u32)
        when "drag" # [text] (a text drag), [type, text, data], or [generation, index] (a widget's, by its handle)
          a = v.as(Array(V))
          if (g = a[0]).is_a?(Int32)
            @w.u8(2_u8)
            @w.u32(g.to_u32!)
            @w.u32(a[1].as(Int32).to_u32!)
            return
          end
          @w.u8(a.size == 1 ? 0_u8 : 1_u8)
          @w.str(a[0].as(String))
          if a.size > 1
            CrymbleUIHost::Wire.write(@w, a[1].as(String?), String?)
            @w.bytes(a[2].as(Bytes))
          end
        when "decoration" # [kind, data]
          a = v.as(Array(V))
          @w.u32(a[0].as(Int32).to_u32)
          @w.bytes(a[1].as(Bytes))
        when "foreign" # [kind, data] or [kind, data, label]
          a = v.as(Array(V))
          @w.u32(a[0].as(Int32).to_u32)
          CrymbleUIHost::Wire.write(@w, a[2]?.try(&.as(String)), String?)
          @w.bytes(a[1].as(Bytes))
        else raise "encoder: no kind #{kind}"
        end
      end
    end
  end

  # A value of `kind` read back (a call's answer, a payload), as the Rust runtime reads one
  def self.get(kind : String, r : CrymbleUIHost::Reader, dump : Dump = Enc.dump) : V
    k = kind.split('~')[0]
    if k.starts_with?("opt:")
      r.u8 == 0 ? nil : get(k[4..], r, dump)
    elsif k.starts_with?("arr:") || k.starts_with?("set:")
      Array(V).new(r.u32.to_i) { get(k[4..], r, dump) }
    elsif k.starts_with?("struct:")
      dump.structs[k[7..]].map { |(_, fk)| get(fk, r, dump).as(V) }.as(V)
    elsif k.starts_with?("enum:") || k == "i32"
      r.i32
    else
      case k
      when "str"  then r.str
      when "u8"   then r.u8
      when "bool" then r.u8 == 1
      when "f64"  then r.f64
      when "span" then Time::Span.new(nanoseconds: r.i64)
      when "bytes" then r.bytes.dup
      when "nil"  then nil
      when "drag" # [text], [type, text, data], or a widget's [generation, index, type, text]
        case r.u8
        when 0 then [r.str] of V
        when 2 then [r.u32.to_i32, r.u32.to_i32, r.str, r.present? ? r.str : nil] of V
        else        [r.str, r.present? ? r.str : nil, r.bytes.dup] of V
        end
      else             raise "encoder: cannot read #{kind}"
      end
    end
  end

  # The foreign side of a spec: its state's build written with a fresh Ui each time, its actions run from the
  # handler table of the build that made them (as the Rust runtime keeps them)
  class Foreign(S) < CrymbleUIHost::Foreign
    include Twins::Answering
    getter state : S
    getter builds = 0
    @ui = Enc::Ui.new

    def initialize(@state : S, &@build : Enc::Ui, S -> Nil)
    end

    # What a broken foreign side would send instead of its build (the refusal specs)
    property mangle : Proc(Bytes, Bytes)? = nil

    def build_bytes : Bytes
      @builds += 1
      @ui = Enc::Ui.new
      @build.call(@ui, @state)
      (m = @mangle) ? m.call(@ui.bytes.dup) : @ui.bytes
    end

    # A slot outside every build's table (bit 31): a command block's, kept until it fires
    def command_slot(&block : CrymbleUIHost::Reader -> Nil) : Int32
      @commands << block
      (@commands.size - 1) | Int32::MIN
    end

    @commands = [] of Proc(CrymbleUIHost::Reader, Nil)

    def event(slot : UInt32, payload : Bytes) : Bool
      r = CrymbleUIHost::Reader.new(payload)
      slot.bit(31) == 1 ? @commands[slot & 0x7FFF_FFFF].call(r) : @ui.handlers[slot].call(r)
      true
    end
  end
end
