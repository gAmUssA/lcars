-- One read of a Rex session for Ops (`rex do -s SESSION -e <this>`): the
-- session's layout plus, for every terminal block, its program status,
-- terminal title and process (for the working directory).
local T = "com.superlogical.terminal"
local view = rex.session.view{}
local blocks = {}
for _, w in ipairs(view.windows or {}) do
  for _, layer in ipairs(w.layers or {}) do
    for _, b in ipairs(layer.blocks or {}) do
      if b.creator_name == T then
        local entry = {}
        for _, m in ipairs({"program_status", "title", "process"}) do
          local ok, value = pcall(rex.block.call, T, m, {block_id = b.block_id})
          if ok then entry[m] = value end
        end
        blocks[b.block_id] = entry
      end
    end
  end
end
return {view = view, blocks = blocks}
