module CrymbleUIHost
  # A binding the host keeps for the foreign side (host/docs/dump_format.md, "Bindings"), of any type
  module Bound
    # the build that placed it last (the attempt that replayed it)
    abstract def placed_in : Int32
    # it tells nothing more (its key left)
    abstract def dispose : Nil
  end

  # THE SOURCE OF A BINDING, and its watch. The Source is crymbleui's own plain `Source(T)`, which the bound widget
  # adopts as its cell (crymbleui's `bind:`) and writes: no subclass of it, so crymbleui's Sources of T stay one type
  # (a subclass would make every `Source(T)` of crymbleui a virtual type, paid in every app's frames). A changed write
  # is seen by a node of crymbleui's own that reads the Source (a `Cached(Bool)`, a type crymbleui has already): its
  # `on_dirty` hook fires once at the write, tells the foreign side the value at the binding's place in the build that
  # placed it last, and reads the Source again to watch the next write. crymbleui's equal write marks nothing, so
  # tells nobody; the build's own value is written with the telling off - the foreign side sent it, and an event
  # inside its build would come back into it
  class BoundSource(T)
    include Bound
    # its key (Bindings#bound)
    getter key : Key
    getter place : UInt32 = 0_u32
    getter placed_in : Int32 = 0
    getter source : CrymbleUI::Source(T)
    @watch : CrymbleUI::Cached(Bool)
    @quiet = false

    def initialize(value : T, @app : Bindings, @key : Key)
      source = @source = CrymbleUI::Source(T).new(value)
      @watch = CrymbleUI::Cached(Bool).new { source.get; true }
      @watch.on_dirty = ->{ written; nil }
      @watch.get
    end

    # A changed write: watched again, then told (unless it is the build's own)
    private def written : Nil
      @watch.get
      @app.bound_written(self, @source.get) unless @quiet
    end

    # Placed by build `generation` at `place`, with the build's `value`: written without telling
    def placed(value : T, @place : UInt32, @placed_in : Int32) : Nil
      @quiet = true
      @source.set(value)
    ensure
      @quiet = false
    end

    # Its key left: the watch lets go of the Source (a widget that still holds it writes it untold)
    def dispose : Nil
      @watch.dispose
    end
  end

  # A binding's key: the id of the innermost container with one around the element first given it, the element's own
  # id, its ordinal among the bindings of that container, own id and type given before it in the build, its type
  alias Key = {String?, String?, Int32, String}

  # The bindings of a build (GenApp): the check of the places its elements name and of its values, the Sources kept
  # across builds by key, the events of bound writes
  module Bindings
    # A bound write's event: BOUND | the binding's place in the live build (bits 30 and 29; host/docs/dump_format.md)
    BOUND = 0x6000_0000_u32
    # the places a build can number: what the slot carries below BOUND's bits
    PLACES = 0x2000_0000_u32

    # the Sources kept, by key (their type in the key: a key whose type changes gets a fresh Source, never a cast)
    @bound = {} of Key => Bound
    # the stream being checked: each place's type (by name) and its value's check, in place order; whether its values
    # were met; then each value's offset in the stream
    @bind_types = [] of {String, Proc(Reader, Nil)}
    @binds_met = false
    @bind_offsets = [] of Int32
    @binds_end_at = 0
    # the replay: the stream, the Source each place made, the ordinals given under each (container id, own id, type)
    @bind_bytes = Bytes.empty
    @bind_reader = Reader.new(Bytes.empty)
    @bind_made = [] of Bound?
    @bind_ordinals = {} of {String?, String?, String} => Int32
    @bound_payload = Writer.new

    # How many Sources the host keeps (the specs read it)
    def kept_bindings : Int32
      @bound.size
    end

    # The app ended: no Source is kept, none tells
    def forget_bindings : Nil
      @bound.each_value(&.dispose)
      @bound.clear
    end

    # The check pass begins a build's stream
    private def binds_begin : Nil
      @bind_types.clear
      @bind_offsets.clear
      @binds_met = false
    end

    # A `bind:` argument in the stream being checked: its place - a new place the next one, a place met before of the
    # same type
    def check_bound(r : Reader, t : T.class) : Nil forall T
      r.refuse("a binding in a matrix's cell: a cell is made when crymbleui asks, outside its build") if @in_cell
      i = r.u32
      r.refuse("binding place #{i} is past the places an event slot carries (2^29): BOUND | place names it") if i >= PLACES
      if i == @bind_types.size
        @bind_types << {T.name, ->(x : Reader) { Wire.check(x, T); nil }}
      elsif i > @bind_types.size
        r.refuse("binding place #{i} before place #{@bind_types.size}: a build numbers its bindings as it first places them")
      elsif (had = @bind_types[i][0]) != T.name
        r.refuse("binding place #{i} is a #{had} and a #{T.name}: one binding has one type")
      end
    end

    # The build's values (after u16 0xFFFE), once, one for each place, each of its place's type
    private def check_binds(r : Reader) : Nil
      r.refuse("a second section of binding values (u16 0xFFFE): a build sends its values once") if @binds_met
      @binds_met = true
      n = r.u32
      r.refuse("#{n} binding values for #{@bind_types.size} bindings placed: one value each") unless n == @bind_types.size
      @bind_types.each do |(_, check)|
        @bind_offsets << r.pos
        check.call(r)
      end
      @binds_end_at = r.pos
    end

    # The replay passes the values' section: each place reads its value where an element places it
    private def skip_binds(r : Reader) : Nil
      r.seek(@binds_end_at)
    end

    # The stream is checked whole: placed bindings need their values
    private def binds_end(r : Reader) : Nil
      return if @binds_met || @bind_types.empty?
      r.refuse("#{@bind_types.size} bindings placed and no values sent (u16 0xFFFE): a build sends a value for each")
    end

    # The replay begins: the stream whose values its places read
    private def binds_replay(bytes : Bytes) : Nil
      @bind_bytes = bytes
      @bind_made.clear
      @bind_types.size.times { @bind_made << nil }
      @bind_ordinals.clear
    end

    # The Source of the binding at `place`, given to an element whose own id is `id`: the one this build made for the
    # place already, else the one kept under its key - (the innermost container with an id, the element's own id, its
    # ordinal among this build's bindings of that container, own id and T, T) -, else a new one; the build's value
    # written into it without telling. An element with an id keeps its Source wherever it moves in its container; one
    # without keeps it by its order among its container's id-less bindings of T
    def bound(place : UInt32, t : T.class, id : String?) : CrymbleUI::Source(T) forall T
      i = place.to_i32
      if made = @bind_made[i]
        return made.as(BoundSource(T)).source
      end
      value = Wire.read(@bind_reader.reset(@bind_bytes).seek(@bind_offsets[i]), T)
      anchor = bind_anchor
      counted = {anchor, id, T.name}
      ordinal = @bind_ordinals[counted]? || 0
      @bind_ordinals[counted] = ordinal + 1
      key = {anchor, id, ordinal, T.name}
      src = @bound[key]?.try(&.as(BoundSource(T))) || BoundSource(T).new(value, self, key).tap { |s| @bound[key] = s }
      src.placed(value, place, @attempt)
      @bind_made[i] = src
      src.source
    end

    # The id of the innermost container with one that the element being replayed goes into (nil: none)
    private def bind_anchor : String?
      w = current_container
      while w
        w.id.try { |id| return id }
        w = w.parent
      end
      nil
    end

    # The build went live: a key it did not place leaves (its Source tells nothing more)
    private def binds_live : Nil
      return if @bound.empty?
      @bound.reject! do |_, s|
        gone = s.placed_in != @attempt
        s.dispose if gone
        gone
      end
    end

    # A changed write of `src`: told to the foreign side at its place in the build that placed it last (the live one,
    # or the one being replayed, whose table the foreign side holds already). It writes the app's state (the field),
    # so it is an event that ran the app's code: the matrices' span memos drop, as after an action
    def bound_written(src : BoundSource(T), value : T) : Nil forall T
      request_rebuild if app_event(BOUND | src.place, encode_payload(@bound_payload, {value}))
    end
  end
end
