; The Ferry Chest. Original stock game. Evidence and verdict belong to
; the case. A curator request uses ABI 1 with an authored frame backend.
.p816
.smart
.include "hw.inc"
.include "ppu_init.inc"
.segment "CODE"
.ifdef MUSEUM_GAME
    jmp reset
    jmp live_done
    jmp live_cancel
    jmp live_choose
.endif
RT_FRAGMENT_CAP = 28
.include "story_runtime.inc"
MAP = $0800
LAST_PAD = $40
PICK = $42
SEEN = $44
VIEW = $46
NOTE = $48
REQUEST = $4a
READY = $0010
; Absolute game words are separate from the runtime direct page at $1200.
.include "pad_map.inc"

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
    phk
    plb
    lda #$1200
    tcd
    lda #1
    stz a:TURN_ACTIVE
    stz a:TURN_CONFLICT
    stz a:TURN_PROBED
    stz a:TURN_PRODUCT
    jsr rt_init
.ifdef MUSEUM_GAME
    jsr read_live_file
.else
    jsr read_case
.endif
    rep #$20
    .a16
    ; A button held through power-on is not a press until it is released.
    lda #$ffff
    sta a:LAST_PAD
    sep #$20
    .a8
    lda #$8f
    sta INIDISP
    ppu_quiet
    stz NMITIMEN
    stz HDMAEN
    stz a:READY
    stz TS
    stz BG1SC
    lda #1
    sta BGMODE
    sta TM
    lda #5
    sta BG12NBA
    stz BG1HOFS
    stz BG1HOFS
    lda #$ff
    sta BG1VOFS
    stz BG1VOFS
    stz CGADD
    ldx #0
@colors:
    lda colors,x
    sta CGDATA
    inx
    cpx #32
    bne @colors
    lda #$80
    sta VMAIN
    ldx #$5000
    stx VMADD
    lda #1
    sta a:$4300
    lda #$18
    sta a:$4301
    ldx #tiles
    stx a:$4302
.ifdef MUSEUM_GAME
    lda #$8f
    sta a:$4304
.else
    stz a:$4304
.endif
    ldx #MUSEUM_TILE_BYTES
    stx a:$4305
    lda #1
    sta a:$420b
    rep #$20
    .a16
@new_case:
.ifdef MUSEUM_GAME
    lda #0
    sta f:LIVE_RENDER
    sta f:LIVE_FINISHED
    sta f:VISIT_PAIR
.endif
    stz a:VISIT_NOTE
    stz a:PICK
    stz a:SEEN
@hall:
.ifdef MUSEUM_GAME
    lda #0
    sta f:LIVE_RENDER
.endif
    stz a:VIEW
    stz a:NOTE
    jsr rt_cancel
@paint:
    jsr paint
    sep #$20
    .a8
    lda #1
    sta a:READY
    sta NMITIMEN
@poll:
    jsr pad_edge
    .a16
    ldx a:VIEW
    cpx #6
    bne @archive_key
    jmp @turn_keys
@archive_key:
    cpx #5
    bne @open_file
.ifdef MUSEUM_GAME
    bit #$0040
    beq :+
    ldx a:FILE_PAIR
    beq :+
    lda a:FILE_TAB
    eor #1
    sta a:FILE_TAB
    jmp @paint
:
.endif
    bit #$8000
    beq @poll
    lda a:FILE_RETURN
    sta a:VIEW
    jmp @paint
@open_file:
    bit #$2000
    beq @check_solved
    ldy a:CASE_VALID
    beq @check_solved
    cpx #0
    beq @archive
    cpx #3
    bne @check_solved
@archive:
.ifdef MUSEUM_GAME
    phx
    jsr read_live_file
    stz a:FILE_TAB
    plx
.endif
    stx a:FILE_RETURN
    lda #5
    sta a:VIEW
    jmp @paint
@check_solved:
    cpx #3
    bne @open
    bit #$1000
.ifdef MUSEUM_GAME
    bne :+
    jmp @poll
:
    jmp @new_case
.else
    bne @new_case
    bra @poll
.endif
@open:
    bit #$8000
.ifdef MUSEUM_GAME
    beq :+
    jmp @hall
:
.else
    bne @hall
.endif
    ; The hall and its inspect-first reminder share the exhibit legend.
    cpx #0
    beq @hall_pick
    cpx #4
    bne @inspect_key
@hall_pick:
    bit #$0100
    beq @left
    lda a:PICK
    inc a
    cmp #3
    bcc @pick
    lda #0
    bra @pick
@left:
    bit #$0200
    beq @inspect_key
    lda a:PICK
    bne :+
    lda #3
:
    dec a
@pick:
    sta a:PICK
    jmp @hall
@inspect_key:
    cpx #1
    bne @read
    bit #$0300
    beq @read
    ldx #1
    bit #$0200
    bne :+
    ldx #3
:
    stx a:TURN_ANGLE
    jsr enter_turn
    jmp @poll
@read:
    bit #$0080
    beq @claim
    ldx a:PICK
    lda mask,x
    and #255
    ora a:SEEN
    sta a:SEEN
    lda #1
    sta a:VIEW
    stz a:NOTE
    jmp @paint
@claim:
    bit #$4000
    beq @curator
    ldx a:PICK
    lda mask,x
    and a:SEEN
    and #255
    beq @need
    lda stamps,x
    and #255
    cmp #1
    bne @wrong
    lda cuts,x
    and #255
    cmp #2
    bne @wrong
.ifdef MUSEUM_GAME
    jsr file_live_case
.else
    jsr file_case
.endif
    lda #3
    bra @verdict
@wrong:
    lda #2
    bra @verdict
@need:
    lda #4
@verdict:
    sta a:VIEW
    stz a:NOTE
    jmp @paint
@curator:
.ifdef MUSEUM_GAME
    bit #$0020
    beq :+
    ldx a:VIEW
    cpx #1
    bne @idle
    lda #0
    sta f:LIVE_RENDER
    jsr curator
    jmp @paint
:
.endif
    bit #$0040
    beq @idle
    ldx a:VIEW
    cpx #1
    bne @idle
.ifdef MUSEUM_GAME
    jsr live_request
.else
    jsr curator
.endif
    jmp @paint
@idle:
    jmp @poll
@turn_keys:
    bit #$8000
    beq @turn_note
    jsr leave_turn
    jmp @paint
@turn_note:
    bit #$0040
    beq @turn_right
.ifndef BAD_TURN
    jsr leave_turn
.endif
.ifdef MUSEUM_GAME
    jsr live_request
.else
    jsr curator
.endif
.ifdef BAD_TURN
    jsr leave_turn
.endif
    jmp @paint
@turn_right:
    ldx a:TURN_ANGLE
    bit #$0100
    beq @turn_left
    cpx #4
    bcs @idle
    inx
    bra @angle
@turn_left:
    bit #$0200
    beq @center
    cpx #0
    beq @idle
    dex
    bra @angle
@center:
    bit #$0080
    beq @idle
    ldx #2
@angle:
    stx a:TURN_ANGLE
    jsr turn_matrix
    jmp @poll
.endproc

; Request can refer only to a currently inspected pair. Zero names no
; second object. The returned fragment contains a bounded caption ID.
.proc curator
    .a16
    .i16
    lda a:TURN_ACTIVE
    beq @available
    inc a:TURN_CONFLICT
    rts
@available:
.ifdef TURN_PROBE
    ; Diagnostic alone exercises the first signed product a future
    ; inference backend would issue after acquiring the PPU latch.
    sep #$20
    .a8
    lda #9
    sta M7A
    stz M7A
    lda #$f9
    sta M7B
    rep #$20
    .a16
    lda MPYL
    sta a:TURN_PRODUCT
    inc a:TURN_PROBED
.endif
    stz a:REQUEST
    lda a:PICK
    cmp #1
    beq @cuts
    lda a:SEEN
    and #5
    cmp #5
    bne @cuts
    lda #1
    bra @submit
@cuts:
    lda a:PICK
    beq @start
    lda a:SEEN
    and #6
    cmp #6
    bne @start
    lda #2
@submit:
    sta a:REQUEST
@start:
    lda #REQUEST
    sta z:RT_PROMPT_ADDR
    stz z:RT_PROMPT_BANK
    lda #1
    sta z:RT_PROMPT_LEN
    sta z:RT_OUTPUT_LIMIT
    jsr rt_begin_job
    bcs @done
    jsr rt_step
    lda z:RT_EPOCH
    jsr rt_get_fragment
    beq @done
    lda a:$1300
    inc a
    sta a:NOTE
    sta a:VISIT_NOTE
@done:
    rts
.endproc

.proc rt_advance
    .a16
    .i16
    ldy #0
    lda [RT_ACTIVE_ADDR],y
    and #255
    cmp #3
    bcc :+
    lda #0
:
    sta a:$1300
    lda #1
    sec
    rts
.endproc

; X is a zero-terminated caption in ROM. Y indexes the BG map in bytes.
.proc text
    .a16
@char:
    lda a:0,x
    and #255
    beq @done
    cmp #'A'
    bcc @space
    sec
    sbc #'A'-1
    bra @put
@space:
    lda #0
@put:
    sta a:MAP,y
    iny
    iny
    inx
    bra @char
@done:
    rts
.endproc

.macro say row, label
    ldy #row*64+4
    ldx #label
    jsr text
.endmacro

.proc name
    .a16
    lda a:PICK
    asl
    tax
    lda names,x
    tax
    jmp text
.endproc

.proc paint
    .a16
    .i16
    lda a:VIEW
    cmp #5
    bne :+
    lda #5
    bra @page
:
    cmp #0
    beq @hall
    cmp #4
    beq @hall
    lda a:PICK
    clc
    adc #3
    bra @page
@hall:
    lda a:PICK
@page:
    xba
    asl
    asl
    tax
    ldy #0
@art:
    lda maps,x
    sta a:MAP,y
    inx
    inx
    iny
    iny
    cpy #1024
    bne @art
    ldx #1024
@clear:
    stz a:MAP,x
    inx
    inx
    cpx #2048
    bne @clear
    lda a:VIEW
    cmp #5
    bne :+
    jsr paint_file
    jmp @draw
:
    cmp #0
    bne :+
    jmp @browse
:
    cmp #4
    bne :+
    jmp @need
:
    cmp #2
.ifdef MUSEUM_GAME
    bne :+
    jmp @wrong
:
.else
    beq @wrong
.endif
    cmp #3
    bne :+
    jmp @solved
:
    ldy #16*64+4
    jsr name
    ldx a:PICK
    lda stamps,x
    and #255
    beq @wave
    say 18, gull_label
    bra @notches
@wave:
    say 18, wave_label
@notches:
    ldx a:PICK
    lda cuts,x
    and #255
    cmp #1
    bne @two
    say 20, one_label
    bra @note
@two:
    say 20, two_label
@note:
.ifdef MUSEUM_GAME
    lda f:LIVE_RENDER
    beq :+
    jsr live_caption
    bra @detail_keys
:
.endif
    lda a:NOTE
    beq @detail_keys
    dec a
    asl
    tax
    lda notes,x
    tax
    ldy #22*64+4
    jsr text
@detail_keys:
    say 24, detail_controls
    say 26, turn_open
    jmp @draw
@wrong:
    say 16, rejected
    lda a:PICK
    bne @wrong_stamp
    say 20, missing_cut
    bra @retry
@wrong_stamp:
    say 20, missing_gull
@retry:
    say 24, retry
    bra @draw
@solved:
    say 16, solved
    say 18, win
    say 20, reason
    say 25, restart
    say 26, open_file
    bra @draw
@need:
    say 18, inspect_first
    bra @common
@browse:
    say 18, lost_tag
@common:
    say 16, title
    say 20, ledger
    ldy #22*64+4
    jsr name
    say 24, choose
    say 26, inspect
    lda a:CASE_VALID
    beq @draw
    ; A filed case adds Select to the same legend row.
    say 26, claim_or_file
@draw:
    sep #$20
    .a8
    jsr upload_map
    rep #$20
    .a16
    rts
.endproc
.include "case_file.inc"
.include "turntable.inc"
.ifdef MUSEUM_GAME
.include "live_curator.inc"
.include "live_file.inc"
.endif
mask: .byte 1,2,4
stamps: .byte 1,0,1
cuts: .byte 1,2,2
names: .word lantern,bell,winch
notes: .word alone,both_gulls,both_cuts
lantern: .asciiz "TIDE LANTERN"
bell: .asciiz "GATE BELL"
winch: .asciiz "WINCH KEY"
alone: .asciiz "NO SECOND MATCH ON FILE"
both_gulls: .asciiz "LAMP AND KEY BEAR THE GULL"
both_cuts: .asciiz "BELL AND KEY SHARE TWIN CUTS"
title: .asciiz "THE FERRY CHEST"
lost_tag: .asciiz "ONE FERRY LOT LOST ITS TAG"
ledger: .asciiz "LEDGER  GULL AND TWO CUTS"
choose: .asciiz "LEFT RIGHT CHOOSE  A INSPECT"
inspect: .asciiz "Y FILE CLAIM"
claim_or_file: .asciiz "Y CLAIM   SELECT  CASE FILE"
inspect_first: .asciiz "INSPECT YOUR CHOICE FIRST"
gull_label: .asciiz "MAKER MARK  GULL"
wave_label: .asciiz "MAKER MARK  WAVE"
one_label: .asciiz "TIDE CUTS   ONE"
two_label: .asciiz "TIDE CUTS   TWO"
detail_controls:
.ifdef MUSEUM_GAME
    .asciiz "X LIVE  L AUTHORED  Y CLAIM"
.else
    .asciiz "X AUTHORED NOTE  Y CLAIM"
.endif
back: .asciiz "B RETURN TO HALL"
rejected: .asciiz "CLAIM RETURNED"
missing_cut: .asciiz "ONE CUT SHORT OF THE LEDGER"
missing_gull: .asciiz "THE LEDGER NAMES A GULL"
retry: .asciiz "B HALL     A INSPECT AGAIN"
solved: .asciiz "CASE CLOSED"
win: .asciiz "THE KEY BELONGS TO THE FERRY"
reason: .asciiz "GULL AND TWIN CUTS MATCH"
restart: .asciiz "START  REOPEN CASE"
.byte "TOKENS4SNES-MUSEUM",0
colors: .res 32
maps: .res 6144
tiles: .res MUSEUM_TILE_BYTES
turn_maps: .res 2304
rti_stub: rti
.segment "SAVE_LAYOUT"
.byte "T4SR",1,3
.faraddr CASE_BASE
.word CASE_STRIDE,CASE_BYTES
.byte 2
.ifdef MUSEUM_GAME
.byte "T4SR",1,4
.faraddr V2_BASE
.word V2_STRIDE,V2_BYTES
.byte 2
.endif
.segment "HEADER"
.byte "THE FERRY CHEST      "
.byte $20,2,5,1,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
