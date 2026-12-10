; Player-paced editor. Ordinary polling stays enabled between frame updates.
; A types the selected key, B erases one letter, and Start submits the draft.
.proc edit_prompt
    sep #$30
    .a8
    .i8
    stz a:CUR_R
    stz a:CUR_C
    lda a:$1f70
    sta a:PLEN
    tax
@draft:
    cpx #0
    beq @restored
    dex
    lda a:$1f72,x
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
    bit #$8000
    bne @erase
    bit #$0080
    bne @type
    bit #$0100
    bne @right
    bit #$0200
    bne @left
    bit #$0400
    bne @down
    bit #$0800
    bne @up
    jmp @idle
@up:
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
    stz a:MAP+194
    stz a:MAP+196
    stz a:MAP+198
    jsr draw_prompt
    jsr draw_keys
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
