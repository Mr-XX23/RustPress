;; Sample editor plugin. editor_html returns (ptr, len) of HTML that contains RUSTPRESS_EDITOR_BODY.
(module
  (memory (export "memory") 1)
  (data (i32.const 0) "<section class=\"plugin-editor\" aria-labelledby=\"sample-editor-heading\"><h2 id=\"sample-editor-heading\">Sample editor</h2><p>This plugin replaces the Markdown toolbar. The body is still saved as Markdown.</p><div class=\"field\"><label for=\"body_markdown\">Body</label><textarea id=\"body_markdown\" name=\"body_markdown\" rows=\"16\">RUSTPRESS_EDITOR_BODY</textarea></div></section>")
  (func (export "on_publish"))
  (func (export "editor_html") (result i32 i32)
    (i32.const 0)
    (i32.const 372)
  )
)
