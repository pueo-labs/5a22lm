; Model-free tool loop. No weights and no pad screen.
;
; Direct page stays at $0000. That is not a decision on optimization rule 8
; and not a decision on the ROM bank map. The script after the marker is the
; only copy of the cases. The host parses those same bytes and calls agent::run.
; Records are 96 bytes at WRAM $0400. $0010 = 1 means done.
;
; Around the first round of the first case it reads $2137, then $213C and
; $213D twice each. The inner pair is at WRAM $07E8 and brackets run_round.
; The first step is split at $07D0, $07D4, and $07D8 into the preamble, the
; append, the assemble, and the note. The preamble is split at $07C0 and
; $07C4 into the BUILD clear, the proposal load, and the tool choice.
; The clear is split at $07B8 and $07BC into the opening latch, the
; 48-word zero, and the init stores.
; Step marks at $07E0 and $07E4 are the ends of its first two steps. The
; outer pair is at WRAM $07F0 and includes
; the calls around the procedure.
; That round is the script, not the five-station model round.
; The host core returns 0 for those registers. Those zeros are not a latch
; and not a console time. A bus-clock total from that core is not a console
; time, so this file does not publish one.

.p816
.smart
.include "hw.inc"

SCRIPT   = $0012
REC      = $0014
CASE_I   = $0016
NCASES   = $0018
ROUND    = $001A
NSTEPS   = $001C
NTURNS   = $001E
BUDGET   = $0020
CAP      = $0022
ROUNDS   = $0024
DIVERGE  = $0026
PLEN     = $0028
CLEN     = $002A
NPROP    = $002C
ROOM     = $002E
STOP     = $0030
TOOL     = $0032
BYPH     = $0034
GAP      = $0036
TLEN     = $0038
DIVERGED = $003A
PTR_A    = $0008
PTR_B    = $000A
COUNT    = $000C
PREFIX   = $0800
CARD     = $0820
PROPS    = $0840
TURNS    = $0900
TOKENS   = $0A00
KEPT     = $0A40
BUILD    = $0C00
IMAGE    = $0E00
REC0     = $0400
HV_TAIL  = $07B8
HV_FILL  = $07BC
HV_ZERO  = $07C0
HV_LOAD  = $07C4
HV_PRE   = $07D0
HV_APP   = $07D4
HV_ASM   = $07D8
HV_STEP0 = $07E0
HV_STEP1 = $07E4
HV_BODY  = $07E8
HV_BODY_END = $07EC
HV_OPEN  = $07F0
HV_CLOSE = $07F4
HALF     = 256
TOOL_N   = 5
DONE_T   = 4

.segment "CODE"

.proc rti_stub
    rti
.endproc

.proc read_byte
    sep #$20
    .a8
    lda ($12)
    sta a:$0006
    rep #$20
    .a16
    inc a:SCRIPT
    sep #$20
    .a8
    lda a:$0006
    rts
.endproc

.proc read_word
    rep #$20
    .a16
    lda ($12)
    inc a:SCRIPT
    inc a:SCRIPT
    rts
.endproc

.proc crc_init
    .a8
    .i8
    rep #$20
    .a16
    lda #$ffff
    sta a:$0000
    sep #$20
    .a8
    rts
.endproc

; Byte is in the low half of A. Enter with the index registers at 8 bits.
.proc crc_byte
    .a8
    .i8
    rep #$20
    .a16
    and #$00ff
    xba
    eor a:$0000
    ldy #8
@bit:
    asl a
    bcc @noxor
    eor #$1021
@noxor:
    dey
    bne @bit
    sta a:$0000
    sep #$20
    .a8
    rts
.endproc

; PTR_A is the address. COUNT is the word count.
.proc zero_words
    rep #$30
    .a16
    .i16
    ldx a:PTR_A
@z:
    lda a:COUNT
    beq @done
    lda #0
    sta a:$0000, x
    inx
    inx
    dec a:COUNT
    bra @z
@done:
    rts
.endproc

; PTR_A source, PTR_B dest, COUNT words.
.proc copy_words
    rep #$30
    .a16
    .i16
    ldx a:PTR_A
    ldy a:PTR_B
@c:
    lda a:COUNT
    beq @done
    lda a:$0000, x
    sta a:$0000, y
    inx
    inx
    iny
    iny
    dec a:COUNT
    bra @c
@done:
    rts
.endproc

; Returns A = 0 when the words match, else 1. COUNT is consumed.
.proc words_differ
    rep #$30
    .a16
    .i16
    ldx a:PTR_A
    ldy a:PTR_B
@w:
    lda a:COUNT
    beq @same
    lda a:$0000, x
    sta a:$0080
    lda a:$0000, y
    cmp a:$0080
    bne @diff
    inx
    inx
    iny
    iny
    dec a:COUNT
    bra @w
@same:
    lda #0
    rts
@diff:
    lda #1
    rts
.endproc

; A is a proposal index. Returns the proposal address in A.
.proc prop_ptr
    rep #$30
    .a16
    .i16
    sta a:$0090
    asl a
    sta a:$0092
    lda a:$0090
    asl a
    asl a
    asl a
    asl a
    clc
    adc a:$0092
    clc
    adc #PROPS
    rts
.endproc

; A is a turn index. Returns the turn address in A.
.proc turn_ptr
    rep #$30
    .a16
    .i16
    asl a
    asl a
    asl a
    asl a
    clc
    adc #TURNS
    rts
.endproc

.proc clear_work
    rep #$20
    .a16
    lda #$0020
    sta a:PTR_A
    lda #16
    sta a:COUNT
    jsr zero_words
    rep #$20
    .a16
    lda #$0040
    sta a:PTR_A
    lda #96
    sta a:COUNT
    jsr zero_words
    rep #$20
    .a16
    lda #PREFIX
    sta a:PTR_A
    lda #816
    sta a:COUNT
    jsr zero_words
    rts
.endproc

.proc set_rec
    rep #$30
    .a16
    .i16
    lda a:CASE_I
    asl a
    asl a
    asl a
    asl a
    asl a
    sta a:$0080
    asl a
    clc
    adc a:$0080
    clc
    adc #REC0
    sta a:REC
    rts
.endproc

.proc zero_record
    rep #$20
    .a16
    lda a:REC
    sta a:PTR_A
    lda #48
    sta a:COUNT
    jsr zero_words
    rts
.endproc

.proc load_case
    jsr read_word
    sta a:BUDGET
    jsr read_byte
    sta a:CAP
    jsr read_byte
    sta a:ROUNDS
    jsr read_byte
    sta a:DIVERGE
    jsr read_byte
    sta a:PLEN
    jsr read_byte
    sta a:CLEN
    jsr read_byte
    sta a:NPROP
    rep #$20
    .a16
    lda #0
    sta a:$0096
@prefix:
    rep #$20
    .a16
    lda a:$0096
    cmp a:PLEN
    beq @card0
    jsr read_word
    pha
    rep #$30
    .a16
    .i16
    lda a:$0096
    asl a
    tax
    pla
    sta PREFIX, x
    inc a:$0096
    jmp @prefix
@card0:
    lda #0
    sta a:$0096
@card:
    rep #$20
    .a16
    lda a:$0096
    cmp a:CLEN
    beq @prop0
    jsr read_word
    pha
    rep #$30
    .a16
    .i16
    lda a:$0096
    asl a
    tax
    pla
    sta CARD, x
    inc a:$0096
    jmp @card
@prop0:
    lda #0
    sta a:$0096
@prop:
    rep #$20
    .a16
    lda a:$0096
    cmp a:NPROP
    beq @loaded
    jsr read_word
    pha
    lda a:$0096
    jsr prop_ptr
    sta a:$0094
    rep #$30
    .a16
    .i16
    tax
    pla
    sta a:$0000, x
    jsr read_byte
    rep #$30
    .i16
    ldx a:$0094
    sep #$20
    .a8
    sta a:$0002, x
    jsr read_byte
    rep #$30
    .i16
    ldx a:$0094
    sep #$20
    .a8
    sta a:$0003, x
    jsr read_byte
    rep #$30
    .i16
    ldx a:$0094
    sep #$20
    .a8
    sta a:$0004, x
    rep #$20
    .a16
    lda #0
    sta a:$0098
@obs:
    rep #$30
    .a16
    .i16
    ldx a:$0094
    lda a:$0004, x
    and #$00ff
    cmp a:$0098
    beq @propnext
    jsr read_word
    pha
    rep #$30
    .a16
    .i16
    lda a:$0098
    asl a
    clc
    adc #6
    clc
    adc a:$0094
    tax
    pla
    sta a:$0000, x
    inc a:$0098
    jmp @obs
@propnext:
    inc a:$0096
    jmp @prop
@loaded:
    rts
.endproc

.proc check_limits
    rep #$20
    .a16
    lda a:CAP
    beq @bad
    cmp #5
    bcs @bad
    lda a:ROUNDS
    beq @bad
    cmp #4
    bcs @bad
    lda a:PLEN
    cmp #17
    bcs @bad
    lda a:CLEN
    cmp #17
    bcs @bad
    lda a:NPROP
    cmp #9
    bcs @bad
    lda a:PLEN
    clc
    adc a:CLEN
    cmp a:BUDGET
    beq @room
    bcs @bad
@room:
    lda a:BUDGET
    sec
    sbc a:PLEN
    sec
    sbc a:CLEN
    sta a:ROOM
    lda #0
    sta a:$0096
@olen:
    lda a:$0096
    cmp a:NPROP
    beq @ok
    jsr prop_ptr
    tax
    lda a:$0004, x
    and #$00ff
    cmp #7
    bcs @bad
    inc a:$0096
    jmp @olen
@ok:
    rts
@bad:
    jmp case_fault
.endproc

; Copy the current proposal's observation onto a new turn.
; A later round of a diverging case adds one to the first token.
.proc append_turn
    rep #$30
    .a16
    .i16
    lda a:PTR_A
    sta a:$0070
    lda a:NTURNS
    jsr turn_ptr
    sta a:$0072
    ldx a:$0070
    lda a:$0004, x
    and #$00ff
    sta a:$0074
    ldx a:$0072
    sta a:$0000, x
    lda a:$0070
    clc
    adc #6
    sta a:PTR_A
    lda a:$0072
    clc
    adc #2
    sta a:PTR_B
    lda a:$0074
    sta a:COUNT
    jsr copy_words
    lda a:DIVERGE
    beq @keep
    lda a:ROUND
    beq @keep
    lda a:$0096
    bne @keep
    lda a:$0074
    beq @keep
    lda a:NTURNS
    jsr turn_ptr
    tax
    lda a:$0002, x
    inc a
    sta a:$0002, x
@keep:
    inc a:NTURNS
    rts
.endproc

; Prefix, card, then turns from the newest. A turn that does not fit keeps
; its tail and stops the walk. The list is at most 32 tokens.
.proc assemble
    rep #$30
    .a16
    .i16
    lda #32
    sta a:$0080
    lda #0
    sta a:$0082
    lda a:NTURNS
    sta a:$0084
@walk:
    lda a:$0084
    bne @more
    jmp @emit
@more:
    dec a:$0084
    lda a:$0082
    cmp a:ROOM
    bne @keep
    jmp @emit
@keep:
    lda a:ROOM
    sec
    sbc a:$0082
    sta a:$0086
    lda a:$0084
    jsr turn_ptr
    sta a:$0072
    tax
    lda a:$0000, x
    sta a:$0088
    cmp a:$0086
    beq @whole
    bcc @whole
    lda a:$0086
    sta a:$008A
    lda a:$0088
    sec
    sbc a:$0086
    sta a:$008C
    lda #1
    sta a:$008E
    bra @take
@whole:
    lda a:$0088
    sta a:$008A
    lda #0
    sta a:$008C
    sta a:$008E
@take:
    lda a:$0080
    cmp a:$008A
    bcs @roomy
    jmp @bad
@roomy:
    sec
    sbc a:$008A
    sta a:$0080
    lda a:$008C
    asl a
    clc
    adc #2
    clc
    adc a:$0072
    sta a:PTR_A
    lda a:$0080
    asl a
    clc
    adc #KEPT
    sta a:PTR_B
    lda a:$008A
    sta a:COUNT
    jsr copy_words
    lda a:$0082
    clc
    adc a:$008A
    sta a:$0082
    lda a:$008E
    bne @emit
    jmp @walk
@emit:
    lda a:PLEN
    clc
    adc a:CLEN
    clc
    adc a:$0082
    sta a:TLEN
    cmp #33
    bcs @bad
    lda #PREFIX
    sta a:PTR_A
    lda #TOKENS
    sta a:PTR_B
    lda a:PLEN
    sta a:COUNT
    jsr copy_words
    lda #CARD
    sta a:PTR_A
    lda a:PLEN
    asl a
    clc
    adc #TOKENS
    sta a:PTR_B
    lda a:CLEN
    sta a:COUNT
    jsr copy_words
    lda a:$0080
    asl a
    clc
    adc #KEPT
    sta a:PTR_A
    lda a:PLEN
    clc
    adc a:CLEN
    asl a
    clc
    adc #TOKENS
    sta a:PTR_B
    lda a:$0082
    sta a:COUNT
    jsr copy_words
    jsr crc_tokens
    rts
@bad:
    jmp case_fault
.endproc

.proc crc_tokens
    jsr crc_init
    rep #$20
    .a16
    lda #0
    sta a:$0094
@c:
    rep #$30
    .a16
    .i16
    lda a:TLEN
    asl a
    cmp a:$0094
    beq @done
    bcc @done
    ldx a:$0094
    sep #$20
    .a8
    lda TOKENS, x
    sep #$10
    .i8
    jsr crc_byte
    rep #$20
    .a16
    inc a:$0094
    bra @c
@done:
    rts
.endproc

.proc note_step
    rep #$30
    .a16
    .i16
    lda a:NSTEPS
    sta a:$0080
    asl a
    clc
    adc a:$0080
    asl a
    clc
    adc #BUILD+8
    tax
    sep #$20
    .a8
    lda a:TOOL
    sta a:$0000, x
    lda a:BYPH
    sta a:$0001, x
    rep #$20
    .a16
    lda a:GAP
    sta a:$0002, x
    lda a:TLEN
    sta a:$0004, x
    rts
.endproc

.proc commit_record
    rep #$20
    .a16
    lda a:STOP
    sep #$20
    .a8
    sta BUILD+1
    rep #$20
    .a16
    lda a:NSTEPS
    sep #$20
    .a8
    sta BUILD+2
    rep #$20
    .a16
    lda a:TLEN
    sta BUILD+4
    lda a:$0000
    sta BUILD+6
    lda #TOKENS
    sta a:PTR_A
    lda #BUILD+32
    sta a:PTR_B
    lda a:TLEN
    sta a:COUNT
    jsr copy_words
    rts
.endproc

.proc clear_build
    rep #$20
    .a16
    lda #BUILD
    sta a:PTR_A
    lda #48
    sta a:COUNT
    jsr zero_words
    jsr latch_fill
    rts
.endproc

.proc run_round
    jsr latch_body_open
    jsr clear_build
    rep #$20
    .a16
    lda #0
    sta a:NTURNS
    sta a:NSTEPS
    sta a:$0096
    lda #2
    sta a:STOP
    jsr latch_zero
@props:
    rep #$20
    .a16
    lda a:$0096
    cmp a:NPROP
    bne @open
    jmp @exhausted
@open:
    lda a:NSTEPS
    cmp a:CAP
    bne @take_prop
    jmp @capped
@take_prop:
    lda a:$0096
    jsr prop_ptr
    sta a:PTR_A
    rep #$30
    .a16
    .i16
    tax
    lda a:$0000, x
    sta a:GAP
    sep #$20
    .a8
    lda a:$0002, x
    sta a:$0076
    lda a:$0003, x
    sta a:$0078
    rep #$20
    .a16
    lda a:$0076
    and #$00ff
    cmp #TOOL_N
    bcc @first_ok
    jmp @bad
@first_ok:
    lda a:$0078
    and #$00ff
    cmp #TOOL_N
    bcc @phrase_ok
    jmp @bad
@phrase_ok:
    jsr latch_load
    lda a:GAP
    bmi @phrase
    cmp #HALF
    bcs @first
@phrase:
    lda a:$0078
    and #$00ff
    sta a:TOOL
    lda #1
    sta a:BYPH
    bra @chosen
@first:
    lda a:$0076
    and #$00ff
    sta a:TOOL
    lda #0
    sta a:BYPH
@chosen:
    rep #$30
    .a16
    .i16
    ldx a:PTR_A
    lda a:$0004, x
    and #$00ff
    beq @bad
    cmp #7
    bcs @bad
    cmp a:ROOM
    beq @fits
    bcs @full
@fits:
    lda a:NTURNS
    cmp #8
    bcs @bad
    lda a:CASE_I
    bne @plain
    lda a:ROUND
    bne @plain
    lda a:NSTEPS
    bne @plain
    jmp @marked
@plain:
    jsr append_turn
    jsr assemble
    jsr note_step
    jsr latch_step
@stepped:
    rep #$20
    .a16
    inc a:NSTEPS
    lda a:TOOL
    cmp #DONE_T
    beq @done_stop
    inc a:$0096
    jmp @props
@exhausted:
    lda #2
    sta a:STOP
    jsr assemble
    jmp @commit
@capped:
    lda #2
    sta a:STOP
    jsr assemble
    jmp @commit
@full:
    lda #1
    sta a:STOP
    jsr assemble
    jmp @commit
@done_stop:
    lda #0
    sta a:STOP
@commit:
    jsr commit_record
    jsr latch_body_close
    rts
@bad:
    jmp case_fault
@marked:
    jsr latch_pre
    jsr append_turn
    jsr latch_app
    jsr assemble
    jsr latch_asm
    jsr note_step
    jsr latch_step
    jmp @stepped
.endproc

.proc save_round0
    rep #$20
    .a16
    lda #BUILD
    sta a:PTR_A
    lda a:REC
    sta a:PTR_B
    lda #48
    sta a:COUNT
    jsr copy_words
    rep #$20
    .a16
    lda #BUILD
    sta a:PTR_A
    lda #IMAGE
    sta a:PTR_B
    lda #48
    sta a:COUNT
    jsr copy_words
    rts
.endproc

.proc cmp_round
    rep #$20
    .a16
    lda #BUILD
    sta a:PTR_A
    lda #IMAGE
    sta a:PTR_B
    lda #48
    sta a:COUNT
    jsr words_differ
    beq @same
    lda #1
    sta a:DIVERGED
@same:
    rts
.endproc

; Called after the 48-word BUILD clear, before NSTEPS is stored.
; Only case 0 round 0 stores. Later rounds skip the store.
.proc latch_fill
    rep #$20
    .a16
    lda a:CASE_I
    bne @skip
    lda a:ROUND
    bne @skip
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_FILL
    lda a:OPHCT
    sta a:HV_FILL+1
    lda a:OPVCT
    sta a:HV_FILL+2
    lda a:OPVCT
    sta a:HV_FILL+3
@skip:
    rep #$20
    .a16
    rts
.endproc

; Direct page is $0000, so the counter registers are absolute. The first
; read strobes the latch and is discarded. Only case 0 round 0 step 0 stores.
.proc latch_zero
    rep #$20
    .a16
    lda a:CASE_I
    bne @skip
    lda a:ROUND
    bne @skip
    lda a:NSTEPS
    bne @skip
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_ZERO
    lda a:OPHCT
    sta a:HV_ZERO+1
    lda a:OPVCT
    sta a:HV_ZERO+2
    lda a:OPVCT
    sta a:HV_ZERO+3
@skip:
    rep #$20
    .a16
    rts
.endproc

.proc latch_load
    rep #$20
    .a16
    lda a:CASE_I
    bne @skip
    lda a:ROUND
    bne @skip
    lda a:NSTEPS
    bne @skip
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_LOAD
    lda a:OPHCT
    sta a:HV_LOAD+1
    lda a:OPVCT
    sta a:HV_LOAD+2
    lda a:OPVCT
    sta a:HV_LOAD+3
@skip:
    rep #$20
    .a16
    rts
.endproc

; Direct page is $0000, so the counter registers are absolute. The first
; read strobes the latch and is discarded. Only the first step of case 0
; round 0 reaches these three stores. Later steps take the plain path.
.proc latch_pre
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_PRE
    lda a:OPHCT
    sta a:HV_PRE+1
    lda a:OPVCT
    sta a:HV_PRE+2
    lda a:OPVCT
    sta a:HV_PRE+3
    rts
.endproc

.proc latch_app
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_APP
    lda a:OPHCT
    sta a:HV_APP+1
    lda a:OPVCT
    sta a:HV_APP+2
    lda a:OPVCT
    sta a:HV_APP+3
    rts
.endproc

.proc latch_asm
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_ASM
    lda a:OPHCT
    sta a:HV_ASM+1
    lda a:OPVCT
    sta a:HV_ASM+2
    lda a:OPVCT
    sta a:HV_ASM+3
    rts
.endproc

; Direct page is $0000, so the counter registers are absolute. The first
; read strobes the latch and is discarded. Only case 0 round 0 is stored.
.proc latch_step
    rep #$20
    .a16
    lda a:CASE_I
    bne @skip
    lda a:ROUND
    bne @skip
    lda a:NSTEPS
    beq @step0
    cmp #1
    beq @step1
    bra @skip
@step0:
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_STEP0
    lda a:OPHCT
    sta a:HV_STEP0+1
    lda a:OPVCT
    sta a:HV_STEP0+2
    lda a:OPVCT
    sta a:HV_STEP0+3
    bra @skip
@step1:
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_STEP1
    lda a:OPHCT
    sta a:HV_STEP1+1
    lda a:OPVCT
    sta a:HV_STEP1+2
    lda a:OPVCT
    sta a:HV_STEP1+3
@skip:
    rts
.endproc

.proc latch_body_open
    rep #$20
    .a16
    lda a:CASE_I
    bne @skip
    lda a:ROUND
    bne @skip
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_BODY
    lda a:OPHCT
    sta a:HV_BODY+1
    lda a:OPVCT
    sta a:HV_BODY+2
    lda a:OPVCT
    sta a:HV_BODY+3
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_TAIL
    lda a:OPHCT
    sta a:HV_TAIL+1
    lda a:OPVCT
    sta a:HV_TAIL+2
    lda a:OPVCT
    sta a:HV_TAIL+3
@skip:
    rts
.endproc

.proc latch_body_close
    rep #$20
    .a16
    lda a:CASE_I
    bne @skip
    lda a:ROUND
    bne @skip
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_BODY_END
    lda a:OPHCT
    sta a:HV_BODY_END+1
    lda a:OPVCT
    sta a:HV_BODY_END+2
    lda a:OPVCT
    sta a:HV_BODY_END+3
@skip:
    rts
.endproc

.proc latch_open
    rep #$20
    .a16
    lda a:CASE_I
    bne @skip
    lda a:ROUND
    bne @skip
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_OPEN
    lda a:OPHCT
    sta a:HV_OPEN+1
    lda a:OPVCT
    sta a:HV_OPEN+2
    lda a:OPVCT
    sta a:HV_OPEN+3
@skip:
    rts
.endproc

.proc latch_close
    rep #$20
    .a16
    lda a:CASE_I
    bne @skip
    lda a:ROUND
    bne @skip
    sep #$20
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:HV_CLOSE
    lda a:OPHCT
    sta a:HV_CLOSE+1
    lda a:OPVCT
    sta a:HV_CLOSE+2
    lda a:OPVCT
    sta a:HV_CLOSE+3
@skip:
    rts
.endproc

.proc one_case
    jsr clear_work
    jsr load_case
    jsr check_limits
    jsr set_rec
    jsr zero_record
    rep #$20
    .a16
    lda #0
    sta a:ROUND
    sta a:DIVERGED
@r:
    rep #$20
    .a16
    lda a:ROUND
    cmp a:ROUNDS
    beq @finish
    jsr latch_open
    jsr run_round
    jsr latch_close
    rep #$20
    .a16
    lda a:ROUND
    bne @later
    jsr save_round0
    bra @next
@later:
    jsr cmp_round
@next:
    rep #$20
    .a16
    inc a:ROUND
    jmp @r
@finish:
    rep #$30
    .a16
    .i16
    ldx a:REC
    sep #$20
    .a8
    lda a:DIVERGED
    sta a:$0000, x
    rts
.endproc

.proc reset
    sei
    clc
    xce
    cld
    rep #$30
    .a16
    .i16
    ldx #$01ff
    txs
    ldx #$00ff
    lda #0
    tcd
    sep #$30
    .a8
    .i8
    phk
    plb
    rep #$20
    .a16
    lda #script
    sta a:SCRIPT
    jmp bench_main
.endproc

bench_main:
    rep #$20
    .a16
    stz a:CASE_I
    stz a:NCASES
    sep #$20
    .a8
    jsr read_byte
    sta a:NCASES
bench_loop:
    rep #$20
    .a16
    lda a:CASE_I
    cmp a:NCASES
    beq bench_done
    jsr one_case
    jmp after_case
after_case:
    rep #$20
    .a16
    inc a:CASE_I
    jmp bench_loop
bench_done:
    sep #$20
    .a8
    lda #$01
    sta a:$0010
bench_forever:
    bra bench_forever

case_fault:
    rep #$30
    .a16
    .i16
    ldx #$01ff
    txs
    jsr set_rec
    jsr zero_record
    rep #$30
    .a16
    .i16
    ldx a:REC
    sep #$20
    .a8
    lda #2
    sta a:$0000, x
    jmp after_case

; The marker and each case are one data line. The auditor judges the first
; instruction on a data line and does not read a later instruction in those
; bytes. Splitting a case across lines would make the later bytes a new
; instruction, so keep each case on one line.
marker:
    .byte "TOKENS4SNES-AGENTLOOP", 0
script:
    .byte 8
    ; Agree. Budget 256, cap 4, 3 rounds. Prefix 1 2 3, card 9.
    ; Wide gap 256 tool 0, narrow gap 255 phrase 2, done tool 4, ignored tool 1.
    .byte $00, $01, $04, $03, $00, $03, $01, $04, $01, $00, $02, $00, $03, $00, $09, $00, $00, $01, $00, $01, $01, $0a, $00, $ff, $00, $00, $02, $02, $0b, $00, $0c, $00, $0a, $01, $04, $00, $01, $0d, $00, $00, $01, $01, $01, $01, $0e, $00
    ; Step cap 1. The second proposal is not taken.
    .byte $00, $01, $01, $03, $00, $03, $01, $02, $01, $00, $02, $00, $03, $00, $09, $00, $00, $01, $00, $01, $01, $0a, $00, $ff, $00, $00, $02, $02, $0b, $00, $0c, $00
    ; Context full. Budget 4, prefix 1, observation of six 7s.
    .byte $04, $00, $04, $03, $00, $01, $00, $01, $01, $00, $00, $01, $00, $00, $06, $07, $00, $07, $00, $07, $00, $07, $00, $07, $00, $07, $00
    ; Diverge. Round 1 adds one to the first observation token.
    .byte $00, $01, $04, $02, $01, $01, $01, $01, $01, $00, $02, $00, $00, $01, $04, $00, $01, $03, $00
    ; Tail keep. Budget 8, prefix 1 2, card 3, turns 10..13 then 20..22.
    .byte $08, $00, $04, $03, $00, $02, $01, $02, $01, $00, $02, $00, $03, $00, $00, $01, $00, $01, $04, $0a, $00, $0b, $00, $0c, $00, $0d, $00, $00, $01, $04, $00, $03, $14, $00, $15, $00, $16, $00
    ; Older turn dropped whole. The newer turn fills the room.
    .byte $08, $00, $04, $03, $00, $02, $01, $02, $01, $00, $02, $00, $03, $00, $00, $01, $00, $01, $03, $0a, $00, $0b, $00, $0c, $00, $00, $01, $04, $00, $05, $14, $00, $15, $00, $16, $00, $17, $00, $18, $00
    ; Negative gap. The phrase tool is the done tool.
    .byte $10, $00, $04, $03, $00, $01, $00, $01, $01, $00, $ff, $ff, $00, $04, $01, $05, $00
    ; Empty observation. The reference rejects it. Status is the fault value.
    .byte $08, $00, $01, $01, $00, $01, $00, $01, $01, $00, $00, $01, $00, $00, $00

.segment "HEADER"
title:
    .byte "AGENT LOOP"
    .res 21 - (* - title), $20
    .byte $20, $00, $05, $00, $01, $00, $00
    .word $0000
    .word $0000

.segment "VECTORS"
    .word $0000, $0000
    .word rti_stub, rti_stub, rti_stub, rti_stub
    .word $0000, rti_stub
    .word $0000, $0000
    .word rti_stub, $0000, rti_stub, rti_stub
    .word reset, rti_stub
