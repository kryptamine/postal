-- `:checkhealth postal` says what is missing and which release runs.
local s = ...
local fail = s.fail
local said = s.said
local hint = s.hint

vim.cmd("checkhealth postal")
-- Neovim 0.13 runs the checks async and sets the filetype once they are written.
if not vim.wait(10000, function()
	return vim.bo.filetype == "checkhealth"
end) then
	fail("checkhealth never finished")
end

local health = said(0)
-- A postal of another release than the plugin's is told
local release = os.getenv("POSTAL_BIN") and ", as the plugin" or "is 0.0.1 and the plugin "
local wanted = {
	"runs `postal thread show`",
	hint,
	"npm install -g postal-acp-package",
	"https://example.com/binary",
	release,
}
for _, want in ipairs(wanted) do
	if not health:find(want, 1, true) then
		fail("checkhealth lacks " .. vim.inspect(want) .. " in " .. vim.inspect(health))
	end
end

vim.cmd("bwipeout!")
