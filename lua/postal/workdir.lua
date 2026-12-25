-- The directory an agent runs in: its tools find no Draft or header on disk,
-- only the attachments fetched there (ADR 0047).
local config = require("postal.config")
local requirements = require("postal.requirements")
local run = require("postal.run")

local M = {}

local Workdir = {}
Workdir.__index = Workdir

function M.new()
	local path = vim.fn.tempname()
	vim.fn.mkdir(path, "p")
	-- Resolved, as an agent compares a file's real path with it.
	return setmetatable({ path = vim.uv.fs_realpath(path) or path, fetches = {} }, Workdir)
end

--- Fetches attachment `number` of the Message with ID `message`, and calls
--- `done(path, failure)` once, even when the directory is removed first.
function Workdir:fetch(message, number, done)
	local fetch = {}
	self.fetches[fetch] = true
	local args = { "attachment", "save", message, tostring(number), "--dir", self.path }
	fetch.job = run.start(args, function(result)
		self.fetches[fetch] = nil
		-- Before the code: a killed job's is 0.
		if self.removed then
			done(nil, "the chat about this mail has ended")
		elseif result.code == 0 then
			done(vim.trim(result.stdout))
		else
			done(nil, requirements.command(config.options.cmd, "attachment save", result.stderr))
		end
	end)
end

--- Removes the directory and what is in it, once no fetch is left to write
--- there.
function Workdir:remove()
	self.removed = true
	for fetch in pairs(self.fetches) do
		if fetch.job then
			fetch.job:kill(9)
			fetch.job:wait()
		end
	end

	vim.fn.delete(self.path, "rf")
end

return M
