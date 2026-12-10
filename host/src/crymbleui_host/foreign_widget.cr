# A WIDGET WRITTEN IN THE FOREIGN LANGUAGE: an ordinary crymbleui leaf, placed by the host builder `custom`
# (owners.cr). Its data is ONE reactive property, read by its measure (a layout input) and by its paint, so crymbleui's
# own rule applies: a changed data re-asks the measure, lays out again only when the size it answers changed, and
# repaints; an equal one is no write and costs nothing. Both answers come from the foreign side as data - a size, and a
# paint list replayed into PrimitiveBuilder's emitters - through the Foreign the build was written by.
module CrymbleUIHost
  # A paint list replayed into the PrimitiveBuilder that includes this: emitter ops until the list ends, checked whole
  # before any runs (derive.cr writes each op's check and replay into this module)
  module PaintReplay
    def replay_paint_list_of(bytes : Bytes) : Nil
      r = Reader.new(bytes)
      until r.done?
        check_paint(r.u16.to_i32, r, 0)
      end
      r = Reader.new(bytes)
      until r.done?
        replay_paint(r.u16.to_i32, r)
      end
    end
  end

  class ForeignWidget < Widget
    include PrimitiveBuilder
    include LeafLayout
    include PaintReplay

    # its own: written by its build alone, as the foreign side's typed value encoded it (public, it would be a property
    # a handle writes - untyped bytes that the foreign side's reading may not take)
    private reactive_property data : Bytes = Bytes.empty
    # which of the foreign side's widget types answers its measure and paint
    getter kind : UInt32
    # what names it where it has no id (crymbleui's `label`: its path-id segment), as the foreign side's type answers
    # it; nil: its class
    getter label : String?

    def initialize(@foreign : Foreign, widget : ForeignData, id : String?, @action : Proc(Nil)?)
      super(id: id)
      @kind = widget.kind
      @label = widget.label
      self.data = widget.data
    end

    def perform_measure(constraints : BoxConstraints) : Size
      @foreign.measure(@kind, data, constraints)
    end

    def to_primitives(bounds : Rect) : Array(DrawPrimitive)
      @foreign.paint(@kind, data, bounds) { |list| primitives { replay_paint_list_of(list) } }
    end

    def on_click
      @action.try(&.call)
    end
  end
end
