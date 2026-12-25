-- Runs `postal` itself without holding the editor.
local config = require("postal.config")

local M = {}

--- Runs `postal` with `args` and calls `done(result)` once, on the main loop
--- and after this returns, whether it ran or could not start; returns its
--- job, or nil when it could not start.
function M.start(args, done)
	local command = vim.list_extend({ config.options.cmd }, args)
	local finish = vim.schedule_wrap(done)
	local ok, job = pcall(vim.system, command, { text = true }, finish)
	if ok then
		return job
	end

	finish({ code = -1, stderr = "postal: " .. tostring(job) })
end

return M
