; Player-paced editor. Ordinary polling stays enabled between frame updates.
; A types the selected key, B erases one letter, and Start submits the draft.
.proc edit_prompt
    sep #$30
    .a8
    .i8
    stz a:CUR_R
    stz a:CUR_C
.ifndef ACTION_PANEL
    stz a:STARTER_OFFSET
.endif
    lda a:$1f70
    sta a:PLEN
    tax
@draft:
    cpx #0
    beq @restored
    dex
    lda a:$1f72,x
.ifdef WIDE_DRAFT
    cmp #32
    bne :+
    lda #64
:
.endif
    sec
    sbc #64
    sta a:PROMPT,x
    bra @draft
@restored:
    rep #$20
    .a16
    lda a:$4218
    sta a:$0540
    sep #$20
    .a8
    lda #1
    sta a:ROW
    sta a:COL
    ldy #0
@label:
    phy
    lda edit_hint,y
    jsr put_tile
    ply
    iny
    cpy #edit_hint_end-edit_hint
    bne @label
    jsr draw_prompt
    jsr draw_keys
.ifdef STATION_PLAY
    jsr station_editor_hint
.endif
.ifndef ACTION_PANEL
    jsr draw_starter_panel
.endif
    jsr program_ppu
    lda #1
    sta NMITIMEN
@display:
    lda a:$4212
    bmi @display
@blank:
    lda a:$4212
    bpl @blank
@busy:
    lda a:$4212
    bpl @display
    and #1
    beq @busy
@ready:
    lda a:$4212
    bpl @display
    and #1
    bne @ready
    rep #$20
    .a16
    lda a:$0540
    eor #$ffff
    and a:$4218
    ; Preserve all twelve edge bits across the state update.
    pha
    lda a:$4218
    sta a:$0540
    pla
    bit #$1000
    beq @editing
    jmp @submit
@editing:
.ifdef TERMINAL_SETTINGS
    bit #$0040
    beq :+
    sep #$20
    .a8
    lda f:TERMINAL_DECODE_MODE
    inc a
    and #3
    sta f:TERMINAL_DECODE_MODE
    jmp @paint
:
    .a16
.endif
    bit #$8000
.ifdef ACTION_PANEL
    bne @erase
.else
    beq :+
    jmp @erase
:
.endif
    bit #$0080
.ifdef WIDE_DRAFT
    beq :+
    jmp @type
:
.else
    bne @type
.endif
    bit #$0100
    bne @right
    bit #$0200
    bne @left
    bit #$0400
    bne @down
    bit #$0800
    bne @up
.ifndef ACTION_PANEL
    bit #$0020
    bne @previous_card
    bit #$0010
    bne @next_card
    bit #$4000
    bne @use_card
.ifdef WIDE_DRAFT
    bit #$2000
    bne @space
.endif
.endif
    jmp @idle
.ifndef ACTION_PANEL
.ifdef WIDE_DRAFT
@space:
    sep #$20
    .a8
    ldx a:PLEN
    cpx #DRAFT_CAP
    bcs :+
    stz a:PROMPT,x
    inc a:PLEN
:
    jmp @paint
.endif
@previous_card:
    sep #$20
    .a8
    lda a:STARTER_OFFSET
    bne :+
    lda #9
:
    sec
    sbc #3
    bra @select_card
@next_card:
    sep #$20
    .a8
    lda a:STARTER_OFFSET
    clc
    adc #3
    cmp #9
    bne @select_card
    lda #0
@select_card:
    sta a:STARTER_OFFSET
    bra @paint
@use_card:
    sep #$20
    .a8
    ldx a:STARTER_OFFSET
    ldy #0
@copy_card:
    lda starter_letters,x
    sta a:PROMPT,y
    inx
    iny
    cpy #3
    bne @copy_card
    sty a:PLEN
    bra @paint
.endif
@up:
    .a16
    lda #3
    bra @apply
@right:
    lda #0
    bra @apply
@left:
    lda #1
    bra @apply
@down:
    lda #2
    bra @apply
@type:
    lda #4
@apply:
    sep #$20
    .a8
    jsr apply_event
    bra @paint
@erase:
    sep #$20
    .a8
    ldx a:PLEN
    beq @again
    dex
    stx a:PLEN
    stz a:PROMPT,x
@paint:
    rep #$20
    .a16
.ifdef WIDE_DRAFT
    ldx #2*(DRAFT_CAP-1)
@clear_draft:
    stz a:MAP+194,x
    dex
    dex
    bpl @clear_draft
.else
    stz a:MAP+194
    stz a:MAP+196
    stz a:MAP+198
.endif
    jsr draw_prompt
    jsr draw_keys
.ifndef ACTION_PANEL
    jsr draw_starter_name
.endif
    ; The composer has finished. Transfer its stable 2 KiB map at VBlank.
    sep #$30
    .a8
    .i8
@active:
    lda a:$4212
    bmi @active
@vblank:
    lda a:$4212
    bpl @vblank
    stz VMADD
    stz VMADD+1
    lda #1
    sta a:$4300
    lda #$18
    sta a:$4301
    rep #$20
    .a16
    lda #MAP
    sta a:$4302
    lda #2048
    sta a:$4305
    sep #$20
    .a8
    lda #$7e
    sta a:$4304
    lda #1
    sta a:$420b
    bra @again
@idle:
    sep #$20
    .a8
@again:
    jmp @display
@submit:
    sep #$20
    .a8
    stz NMITIMEN
    ; Auto-read just completed inside VBlank. Replace the editor hint
    ; before starting the tokenizer so the button has visible feedback.
    rep #$20
    .a16
    lda #32
    sta VMADD
    sep #$20
    .a8
    ldx #0
@status:
    lda writing_hint,x
    sta VMDATAL
    stz VMDATAL+1
    inx
    cpx #32
    bne @status
    rts
.endproc

; A TYPE   B ERASE   START RUN
edit_hint: .byte 1,0,20,25,16,5,0,0,2,0,5,18,1,19,5,0,0,19,20,1,18,20,0,18,21,14
edit_hint_end:
.ifdef ACTION_PANEL
writing_hint: .byte 0,19,3,15,18,9,14,7,0,0,2,0,5,4,9,20
.else
writing_hint: .byte 0,23,18,9,20,9,14,7,0,0,2,0,5,4,9,20
.endif
.res 16,0


.ifndef ACTION_PANEL
; One byte of editor-only work. The stored draft and its tokenizer IDs
; stay independent of the highlighted seed.
STARTER_OFFSET = $0548
starter_letters: .byte 6,15,7, 15,23,12, 11,5,25
starter_title: .byte 19,20,1,18,20,5,18
starter_title_end:
starter_help: .byte 12,0,18,0,2,18,15,23,19,5,0,0,0,25,0,21,19,5
starter_help_end:
.ifdef WIDE_DRAFT
space_hint: .byte 19,5,12,5,3,20,0,19,16,1,3,5,0,0,0,5,9,7,8,20,0,3,5,12,12,19
space_hint_end:
.endif

.proc draw_starter_panel
    sep #$30
    .a8
    .i8
    lda #13
    sta a:ROW
    lda #1
    sta a:COL
    ldy #0
@title:
    phy
    lda starter_title,y
    jsr put_tile
    ply
    iny
    cpy #starter_title_end-starter_title
    bne @title
    lda #15
    sta a:ROW
    lda #1
    sta a:COL
    ldy #0
@help:
    phy
    lda starter_help,y
    jsr put_tile
    ply
    iny
    cpy #starter_help_end-starter_help
    bne @help
.ifdef WIDE_DRAFT
    lda #17
    sta a:ROW
    lda #1
    sta a:COL
    ldy #0
@spaces:
    phy
    lda space_hint,y
    jsr put_tile
    ply
    iny
    cpy #space_hint_end-space_hint
    bne @spaces
.endif
    jmp draw_starter_name
.endproc

.proc draw_starter_name
    sep #$30
    .a8
    .i8
    lda #13
    sta a:ROW
    lda #11
    sta a:COL
    ldy a:STARTER_OFFSET
    ldx #3
@letter:
    phx
    phy
    lda starter_letters,y
    jsr put_tile
    ply
    plx
    iny
    dex
    bne @letter
.ifdef TERMINAL_SETTINGS
    jmp draw_decode_setting
.else
    rts
.endif
.endproc
.ifdef TERMINAL_SETTINGS
.include "terminal_decoding.inc"
.endif
.endif
