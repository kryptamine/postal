-- Run by `make smoke` and tests/nvim.rs: the plugin in a bare nvim against
-- a stub `postal` and stub ACP agents. Each section builds on the state the
-- ones before it leave, so they run in this order.
local s = dofile("scripts/smoke/support.lua")
require("postal").setup(s.setup)

-- An error in a scheduled callback leaves a headless nvim running: quit with
-- a status instead, so the check fails rather than hangs.
local ok, err = xpcall(function()
	for _, section in ipairs({
		"draft",
		"review",
		"start",
		"message",
		"signature",
		"markdown",
		"health",
		"help",
		"ends",
	}) do
		assert(loadfile("scripts/smoke/" .. section .. ".lua"))(s)
	end
end, debug.traceback)
if not ok then
	io.stderr:write(err .. "\n")
	vim.cmd("cquit 1")
end

io.stdout:write("smoke: ok\n")
vim.cmd("qall!")
