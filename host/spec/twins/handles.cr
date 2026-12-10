# The handles app of rust/ports/src/handles.rs, as Crystal writes it with crymbleui's DSL: a reference kept from a
# builder and written right after it (`b.enabled = false`), the button below it written through it as well, and
# `find` naming the live tree's widget in an action, written without a rebuild
module Twins
  class Handles < CrymbleUI::App
    property clicks = 0
    # the Paint button (the cross-check's case has none: its Rust half runs without the library, which `find` asks)
    property paint = true

    def build : CrymbleUI::Widget
      window("Handles", 320, 220) do
        vstack(id: "main", spacing: 6, padding: 8.0) do
          off = button("Disabled", id: "off") { }
          off.enabled = false
          tinted = button("Tinted", id: "tinted") { }
          text("Clicks: #{clicks}", id: "count")
          tinted.background_color = CrymbleUI::Color.new(255, 165, 0)
          button("Count", id: "count_button") { self.clicks += 1; request_rebuild }
          if paint
            button("Paint", id: "paint") do
              find("count").as?(CrymbleUI::Text).try(&.text=("painted, no rebuild"))
              find("off").as?(CrymbleUI::Button).try(&.text=("found"))
            end
          end
        end
      end
    end
  end
end
