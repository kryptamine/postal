-- The `From:` of a Postal Draft: the Accounts it may go out from, each as
-- Postal names it in `$POSTAL_ACCOUNTS`, a line each.
local mail = require("postal.mail")

local M = {}

--- The 0-based byte column the address on the `From:` line of buffer `buf`
--- starts at, when the cursor is past its colon; nil anywhere else. `row`
--- is 1-based and `col` a 0-based byte column.
function M.start(buf, row, col)
	local doc = mail.parse(buf)
	local field = doc:field_at(row - 1)
	if not field or field.name ~= "from" or field.row ~= row - 1 then
		return nil
	end

	local start = #doc.lines[row]:match("^[^:]*:%s*")
	if col >= start then
		return start
	end
end

--- Every Account's `From`; empty outside Postal.
function M.list()
	return vim.split(vim.env.POSTAL_ACCOUNTS or "", "\n", { trimempty = true })
end

return M
