; Station Shift WRAM. The ledger survives returning to the editor until reset.
SHIFT_STAGE      = $7e38d0
SHIFT_FILINGS    = $7e38d2     ; two 16-bit actions, indexed by the old stage
SHIFT_MODEL_CALLS = $7e38d6
SHIFT_CURSOR     = $7e38da
SHIFT_PROPOSAL   = $7e38dc
SHIFT_REVISION   = $7e38de     ; stage captured before showing the proposal
SHIFT_MESSAGE    = $7e38e0     ; 0 choose, 1 wrong tool, 2 filed
SHIFT_ROW_BYTES  = $7e38e8
SHIFT_ROW_LIMIT  = $0096       ; embedding scratch is dead after final RMSNorm
