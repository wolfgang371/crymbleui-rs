require "./derive"

# HANDLES (host/docs/dump_format.md, "Handles"): the foreign side names a widget instance by (generation, index) - a
# build's live generation and a place in that generation's table. A build's `.handle()` elements fill its table in the
# order they close; `find` adds to the LIVE table. A build that goes live replaces the live table, so a table never
# outlives its build, and a widget found again answers its place again. A handle is valid while its generation is the
# live one AND its widget lives: it is in the live tree (crymbleui's own answers: not `dead?` - a build, an overlay's
# close or a release disposed it - and `in_live_tree?` - a matrix let its cell go), or it is one of the build's
# unplaced widgets (made by no container, as Crystal's `Button.new`, it lives as long as its build); a write or read
# through an invalid one does nothing and says so.
module CrymbleUIHost
  # One generation's handles: its widgets by place, each once. A place is never given twice (a handle names one
  # instance). `add` lets go of the widgets out of the live tree once the table has doubled since it last looked, so
  # finds of the cells a matrix makes anew, tick after tick, keep it under twice the widgets it holds that are live
  class HandleTable
    @widgets = {} of UInt32 => CrymbleUI::Widget
    @places = {} of UInt64 => UInt32
    @next = 0_u32
    @look_at = 32
    # the build's unplaced widgets, held (by object id): in no tree, they live with their build - with this table, which
    # the next build's replaces; holding them keeps their addresses theirs, so an id here names no other widget
    @unplaced : Hash(UInt64, CrymbleUI::Widget)? = nil

    # The build made `w` unplaced: it lives while this table is the live one
    def unplaced(w : CrymbleUI::Widget) : Nil
      (@unplaced ||= {} of UInt64 => CrymbleUI::Widget)[w.object_id] = w
    end

    # Whether `w` lives, for this table's build: in the live tree, or one of the build's unplaced widgets - what a
    # handle of it may write and read
    def live?(w : CrymbleUI::Widget) : Bool
      !w.dead? && (w.in_live_tree? || @unplaced.try(&.has_key?(w.object_id)) || false)
    end

    # `w`'s place: the one it has, else the next. A live widget new to a table that has doubled since it last looked
    # lets go first of those that no longer live (a build's own are not live yet: its table never sweeps them)
    def add(w : CrymbleUI::Widget) : UInt32
      @places[w.object_id] ||= begin
        if @widgets.size >= @look_at && live?(w)
          @widgets.reject! do |_, x|
            gone = !live?(x)
            @places.delete(x.object_id) if gone
            gone
          end
          @look_at = {32, @widgets.size * 2}.max
        end
        @widgets[@next] = w
        (@next += 1) - 1
      end
    end

    # The widget at place `i`: nil when the table never gave it, or let go of it
    def [](i : UInt32) : CrymbleUI::Widget?
      @widgets[i]?
    end

    def size : Int32
      @widgets.size
    end
  end

  # The handle calls of the boundary's `call` (reserved ops beside the dump's numbering): find, a property's write, a
  # property's read, the live tree's root, a widget's widgets of a class, whether a widget is of a class, the widget
  # under the pointer
  module HandleCalls
    FIND     = 0x8000_0000_u32
    SET      = 0x8000_0001_u32
    GET      = 0x8000_0002_u32
    ROOT     = 0x8000_0003_u32
    FIND_ALL = 0x8000_0004_u32
    IS       = 0x8000_0005_u32
    HOVERED  = 0x8000_0006_u32
    # an announcement on a matrix (`invalidate_all!`): its handle, the def's number among the dump's `grid announce`
    # lines, its arguments (host/docs/dump_format.md, "The adapter")
    ANNOUNCE = 0x8000_0007_u32

    # The head of a set and a get: the handle's generation, its index, the property's number
    def self.read_head(r : Reader) : {UInt32, UInt32, UInt32}
      {r.u32, r.u32, r.u32}
    end

    # find's answer: 0, or 1, the generation and the place
    def self.write_found(w : Writer, found : {UInt32, UInt32}?) : Nil
      if found
        w.u8(1_u8)
        w.u32(found[0])
        w.u32(found[1])
      else
        w.u8(0_u8)
      end
    end

    # find_all's answer: the count, then each place (all of the receiver's generation)
    def self.write_all(w : Writer, places : Array(UInt32)) : Nil
      w.u32(places.size.to_u32)
      places.each { |i| w.u32(i) }
    end
  end
end
