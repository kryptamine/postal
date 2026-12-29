-- An agent that cannot start, or needs a sign-in, says what to do.
local s = ...
local fail = s.fail
local drafts = s.drafts
local setup = s.setup
local said = s.said
local home = s.home

-- An agent wanting a sign-in shows its command
local locked = drafts .. "/3.eml"
vim.fn.writefile({ "To: bob@example.com", "", "hi" }, locked)
home()
vim.cmd.edit(locked)
local locked_buf = vim.api.nvim_get_current_buf()
vim.cmd("PostalAgent locked")
local locked_pane = vim.api.nvim_get_current_buf()
if
	not vim.wait(10000, function()
		local said = table.concat(vim.api.nvim_buf_get_lines(locked_pane, 0, -1, false), "\n")
		return said:find("Run `acp-stub login`.", 1, true) ~= nil
	end)
then
	fail("no sign-in shown: " .. vim.inspect(vim.api.nvim_buf_get_lines(locked_pane, 0, -1, false)))
end

vim.cmd("bwipeout! " .. locked_buf)

--- The pane of agent `name` once it refused a session, saying why.
local function refused(name, draft)
	local file = drafts .. "/" .. draft .. ".eml"
	vim.fn.writefile({ "To: bob@example.com", "", "hi" }, file)
	home()
	vim.cmd.edit(file)
	local buf = vim.api.nvim_get_current_buf()
	vim.cmd("PostalAgent " .. name)
	local pane = vim.api.nvim_get_current_buf()
	-- The cause beside a bare "Internal error", which alone says nothing to fix
	local cause = "The agent failed to start: Internal error: Invalid permissions.defaultMode: auto."
	if not vim.wait(10000, function()
		return said(pane):find(cause, 1, true) ~= nil
	end) then
		fail("no cause shown: " .. vim.inspect(said(pane)))
	end

	local text = said(pane)
	vim.cmd("bwipeout! " .. buf)
	return text
end

-- An old release from before its package moved scope names the new one
local moved = "This is @old-scope/acp-stub, now @new-scope/acp-stub: npm install -g @new-scope/acp-stub"
local moved_said = refused("moved", 4)
if not moved_said:find(moved, 1, true) then
	fail("no hint for a moved package: " .. vim.inspect(moved_said))
end

-- An agent naming itself unlike its package is not told to install anything
local foreign_said = refused("foreign", 5)
if foreign_said:find("npm install", 1, true) then
	fail("a hint for an agent that only names itself otherwise: " .. vim.inspect(foreign_said))
end

-- An agent off PATH says what to do, in the pane and in an error
s.notified = {}
vim.notify = function(msg)
	table.insert(s.notified, msg)
end

-- A key setup() does not know is refused by name, not silently dropped
require("postal").setup(vim.tbl_extend("force", setup, { keys = { nope = "x" } }))
if not (s.notified[1] or ""):find("no key named nope", 1, true) then
	fail("an unknown key passed: " .. vim.inspect(s.notified))
end

s.notified = {}
require("postal").setup(setup)

local function chat(name)
	local file = drafts .. "/" .. name .. ".eml"
	vim.fn.writefile({ "To: bob@example.com", "", "hi" }, file)
	home()
	vim.cmd.edit(file)
	local buf = vim.api.nvim_get_current_buf()
	vim.cmd("PostalAgent " .. name)
	return buf, vim.api.nvim_get_current_buf()
end

local absent_buf, absent_pane = chat("absent")
local hint = "absent needs `postal-no-such-agent`, which is not on PATH"
if not said(absent_pane):find(hint, 1, true) or not (s.notified[1] or ""):find(hint, 1, true) then
	fail("no hint for a missing agent: " .. vim.inspect(said(absent_pane)) .. " " .. vim.inspect(s.notified))
end

vim.cmd("bwipeout! " .. absent_buf)

-- An agent that runs but never answers is ended, not waited for
local chats = require("postal.chat")
local timeout = chats.START_TIMEOUT
chats.START_TIMEOUT = 300
local hung_buf, hung_pane = chat("hung")
local dead_buf, dead_pane = chat("dead")
chats.START_TIMEOUT = timeout
if
	not vim.wait(10000, function()
		return said(hung_pane):find("The agent failed to start: no answer to initialize in 0.3 seconds", 1, true) ~= nil
	end)
then
	fail("a hung agent was waited for: " .. vim.inspect(said(hung_pane)))
end

-- One that ended is told as ended, and not as slow once its time is up
vim.wait(500)
if not said(dead_pane):find("dead ended (3)", 1, true) or said(dead_pane):find("no answer", 1, true) then
	fail("an ended agent was told wrong: " .. vim.inspect(said(dead_pane)))
end

vim.cmd("bwipeout! " .. hung_buf)
vim.cmd("bwipeout! " .. dead_buf)

-- Off PATH, an agent with a package says how to install it, and npx, though
-- there, fetches nothing
local bin = vim.fn.tempname()
local ran = bin .. "/ran"
vim.fn.mkdir(bin, "p")
vim.fn.writefile({ "#!/bin/sh", ("touch '%s'"):format(ran) }, bin .. "/npx")
vim.fn.setfperm(bin .. "/npx", "rwxr-xr-x")
vim.env.PATH = bin .. ":" .. vim.env.PATH
local packaged_buf, packaged_pane = chat("packaged")
for _, want in ipairs({ "npm install -g postal-acp-package", "https://example.com/acp" }) do
	if not said(packaged_pane):find(want, 1, true) then
		fail("no way to install a missing agent: " .. vim.inspect(said(packaged_pane)))
	end
end

if vim.wait(500, function()
	return vim.uv.fs_stat(ran) ~= nil
end) then
	fail("npx ran for a missing agent")
end

vim.cmd("bwipeout! " .. packaged_buf)

s.hint = hint
