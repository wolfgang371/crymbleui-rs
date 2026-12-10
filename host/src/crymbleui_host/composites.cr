require "./owners"

# COMPOSITES: a container class of the foreign app's own (crymbleui's `class InfoCard < VStack` with its `def build`)
# is the twin of the builder it composes - the same widget class, made by the same body, named in the tree by the
# composite (crymbleui's `label`: its path-id segment where it has no id), as the subclass names it by its class.
# Its children are the twin's block, replayed as any container's.
module CrymbleUIHost
  # For each BLOCK BUILDER of `owner` (a public def with a block) either a twin or why not. COMPOSABLE is a body that
  # is exactly `x = X.new(<each parameter by its own name>); attach(x); with_container(x, &<its block>); x`, in a def
  # not declared `: Nil` (a statement places no widget, whatever its body: host/docs/dump_format.md, "Lines") whose
  # block does not answer a widget (a `ret:el` block is the one element it makes, never children): for it this
  # writes, where it expands, the class `ComposedX < X` (its `label` X's, else the composite's name, as a Crystal
  # subclass is named) and, in a module `Composites`, the twin: the same parameters after `named : String`, the same
  # body with `ComposedX.new(..)` - made as the builder makes X (X's own `self.new` included), then named. For every
  # other block builder `Composites::NOT_COMPOSABLE` holds its name and the first part of the shape it fails (the
  # dump's `skip compose` lines). Read from the defs alone: a builder crymbleui adds in that shape is composable, a
  # renamed parameter or a changed default is the twin's too, and one whose body changes shape is not composable any
  # more (host/docs/dump_format.md, "Composites"). `Composites` includes the owner: a default that names the owner's
  # constant is evaluated in the twin as in the builder.
  macro composites_of(owner)
    {% refused = [] of ASTNode %}
    {% composed_bases = {} of String => ASTNode %}
    {% for m in owner.resolve.methods %}
      {% if m.visibility == :public && (m.block_arg || m.accepts_block?) %}
        {%
          b = m.body
          ex = b.is_a?(Expressions) ? b.expressions : [b]
          params = m.args.map(&.name.stringify)
          why = nil
          if !m.return_type.is_a?(Nop) && m.return_type.resolve == ::Nil
            why = "is a statement (declared : Nil): it places no widget"
          elsif m.block_arg && m.block_arg.restriction.is_a?(ProcNotation) && m.block_arg.restriction.output &&
                m.block_arg.restriction.output.resolve <= ::CrymbleUI::Widget
            why = "its block answers a widget (`ret:el`: the one element it makes), not children"
          elsif m.splat_index != nil || m.double_splat
            why = "takes a splat: the twin passes each parameter by its name"
          elsif params.includes?("named") || (m.block_arg && m.block_arg.name.stringify == "named")
            why = "has a parameter `named`: the twin's first is the composite's name"
          elsif ex.size != 4
            why = "is #{ex.size} expression#{ex.size == 1 ? "".id : "s".id}, not the 4 of `x = X.new(..); attach(x); with_container(x, &block); x`"
          elsif !(ex[0].is_a?(Assign) && ex[0].target.is_a?(Var) && ex[0].value.is_a?(Call) &&
                  ex[0].value.name == "new" && ex[0].value.receiver.is_a?(Path))
            why = "begins `#{ex[0]}`, not `x = X.new(..)`"
          elsif !ex[0].value.args.empty?
            why = "passes a positional argument to #{ex[0].value.receiver}.new"
          elsif ex[0].value.block || ex[0].value.block_arg
            why = "passes a block to #{ex[0].value.receiver}.new"
          else
            x = ex[0].target.stringify
            named = ex[0].value.named_args || [] of ASTNode
            own = named.select { |n| n.value.is_a?(Var) && n.value.stringify == n.name.stringify && params.includes?(n.name.stringify) }
            other = named.reject { |n| own.includes?(n) }
            missing = params.reject { |p| own.any? { |n| n.name.stringify == p } }
            if !other.empty?
              why = "passes `#{other[0]}` to #{ex[0].value.receiver}.new: no parameter by its own name"
            elsif !missing.empty?
              why = "does not pass `#{missing[0].id}` to #{ex[0].value.receiver}.new"
            elsif !(ex[1].is_a?(Call) && ex[1].name == "attach" && ex[1].receiver.is_a?(Nop) && ex[1].args.size == 1 &&
                    ex[1].args[0].stringify == x)
              why = "attaches by `#{ex[1]}`, not `attach(#{x.id})`"
            elsif !(m.block_arg && ex[2].is_a?(Call) && ex[2].name == "with_container" && ex[2].receiver.is_a?(Nop) &&
                    ex[2].args.size == 1 && ex[2].args[0].stringify == x && ex[2].block_arg &&
                    ex[2].block_arg.stringify == m.block_arg.name.stringify)
              why = "fills it by `#{ex[2]}`, not `with_container(#{x.id}, &#{m.block_arg ? m.block_arg.name : "block".id})`"
            elsif ex[3].stringify != x
              why = "answers `#{ex[3]}`, not `#{x.id}`"
            else
              # the twin's class is named by its base's short name: one base per name
              base = ex[0].value.receiver.resolve
              short = base.name(generic_args: false).stringify.split("::").last
              if composed_bases[short] && composed_bases[short] != base
                why = "makes #{base}, whose short name is that of #{composed_bases[short]}, composed already: one class Composed#{short.id}"
              else
                composed_bases[short] = base
              end
            end
          end
        %}
        {% if why %}
          {% refused << {m.name.stringify, why.gsub(/\s*\n\s*/, " ")} %}
        {% else %}
          {% base = ex[0].value.receiver.resolve %}
          {% composed = ("Composed" + base.name(generic_args: false).stringify.split("::").last).id %}
          # {{base}} named by the composite it stands for
          class {{composed}} < {{base}}
            @composite_name : String?

            # Named by the composite: what names it where neither an id nor {{base}}'s own label does (no setter: a
            # setter would be a property of the class, which a handle writes)
            def named_by(@composite_name : String) : Nil
            end

            def label : String?
              super || @composite_name
            end
          end

          module Composites
            def {{m.name}}({{ (["named : String".id] + m.args).splat }}, &{{m.block_arg.name}}) : {{composed}}
              {{ex[0].target}} = {{composed}}.new({{named.splat}})
              {{ex[0].target}}.named_by(named)
              {{ex[1]}}
              {{ex[2]}}
              {{ex[3]}}
            end
          end
        {% end %}
      {% end %}
    {% end %}

    module Composites
      include {{owner}}

      # The block builders of {{owner}} that are not composable: each one's name and why (the dump's `skip compose`)
      NOT_COMPOSABLE = [{% for r in refused %} { {{r[0]}}, {{r[1]}} }, {% end %}] of {String, String}
    end
  end

  composites_of(::CrymbleUI::DSL::BuilderMethods)

  # A decoration as the foreign side writes it into a build: the kind whose paint answers its background (kind + 1
  # answers its foreground) and its data (the foreign type's fields; the host never reads them)
  record ForeignDecoration, kind : UInt32, data : Bytes

  # A DECORATED CONTAINER of the foreign app's own (crymbleui's `class FancyCard < DecoratedContainer`): crymbleui's
  # DecoratedContainer, its children the block's, its two hooks painted by the foreign side - the background by the
  # decoration's kind, the foreground by the kind after it - from its data. The data is a plain field, not a reactive
  # property as a custom widget's: nothing lays out by it, and it is written once, when a build makes the container
  # (a rebuild makes a new one, painted anew). Named in the tree by the composite
  class ForeignDecorated < DecoratedContainer
    include PaintReplay

    getter label : String

    def initialize(@foreign : Foreign, decoration : ForeignDecoration, @label : String, **options)
      super(**options)
      @kind = decoration.kind
      @data = decoration.data
    end

    def draw_background(bounds : Rect) : Array(DrawPrimitive)
      @foreign.paint(@kind, @data, bounds) { |list| primitives { replay_paint_list_of(list) } }
    end

    def draw_foreground(bounds : Rect) : Array(DrawPrimitive)
      @foreign.paint(@kind + 1, @data, bounds) { |list| primitives { replay_paint_list_of(list) } }
    end
  end

  module Composites
    # The foreign side this build is written by (the one a decoration's paint asks)
    private abstract def foreign_side : ::CrymbleUIHost::Foreign

    # A decorated container: its parameters after the decoration are DecoratedContainer's constructor's, read here
    {% begin %}
      {% inits = ::CrymbleUI::DecoratedContainer.methods.select { |m| m.name == "initialize" } %}
      {% raise "Composites: DecoratedContainer has #{inits.size} constructors; one is wanted" unless inits.size == 1 %}
      def decorated(named : String, decoration : ::CrymbleUIHost::ForeignDecoration, {{inits[0].args.splat}}, &block) : ::CrymbleUIHost::ForeignDecorated
        d = ::CrymbleUIHost::ForeignDecorated.new(foreign_side, decoration, named, {{inits[0].args.map { |a| "#{a.name}: #{a.name}".id }.splat}})
        attach(d)
        with_container(d, &block)
        d
      end
    {% end %}
  end
end
