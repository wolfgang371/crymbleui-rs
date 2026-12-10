# The badges app of rust/ports/src/badges.rs, as Crystal writes it with crymbleui's DSL (its badges: custom.cr)
require "./custom"

module Twins
  class Badges < CrymbleUI::App
    property unread = 3
    property opened = 0

    def build : CrymbleUI::Widget
      window("Badges", 320, 160) do
        vstack(id: "main", spacing: 6) do
          hstack(spacing: 4) do
            widget(Badge.new("New"))
            widget(Badge.new("#{unread} unread", color: CrymbleUI::Color.new(0xc0, 0x30, 0x30),
              action: -> { self.opened += 1; request_rebuild }))
          end
          widget(Badge.new("A longer label, larger", font_scale: 1, color: CrymbleUI::Color.new(0x60, 0x30, 0x90)))
          button("More", id: "more") { self.unread *= 10; request_rebuild }
          text("Opened: #{opened}", id: "opened")
        end
      end
    end
  end
end
