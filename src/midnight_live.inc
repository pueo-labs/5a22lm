; Persistent radio state lives outside the model's layer scratch.
; 0 idle, 1 waiting, 2 live fragment ready, 3 cancelled.
VOICE_LEN = $7e3306
VOICE_TEXT = $7e3340
CUE_EPOCH = $7e33c0
ARCHIVE_MODE = $7e33c2
; 29 BG3 words: LIVE, one space and 24 generated tiles.
VOICE_ROW = VOICE_TEXT-10

; X tunes the receiver. Install the resident bank only on the first listen.
; After boot both commands are single mailbox writes. The SPC owns the voice.
.proc tune_receiver
    .a8
    .i16
    lda f:CUE_EPOCH
    bne @send
    jsr install_station_audio
    beq @done
@send:
    inc a
    bne :+
    inc a
:
    sta f:CUE_EPOCH
    lda #3
    sta a:$2141
    lda f:CUE_EPOCH
    sta a:$2140
@done:
    rts
.endproc

.proc mute_receiver
    .a8
    lda f:CUE_EPOCH
    beq @done
    inc a
    bne :+
    inc a
:
    sta f:CUE_EPOCH
    stz a:$2141
    sta a:$2140
@done:
    rts
.endproc

.proc request_voice
    .a16
    lda a:PREV
    sta f:$7e3312
    lda a:CLUE
    sta f:$7e3300
    lda a:PICK
    sta f:$7e3302
    lda #1
    sta f:VOICE
    lda #0
    sta f:VOICE_LEN
    sta f:AIR_COUNT
    sta f:$7e33c6
    sta f:VISIBLE_PIECE
    ldx #56
@clear:
    sta f:VOICE_ROW,x
    dex
    dex
    bpl @clear
    ldx #6
@label:
    lda live_tiles,x
    sta f:VOICE_ROW,x
    dex
    dex
    bpl @label
    jsr repaint
    sep #$20
    .a8
    jsr tune_receiver
    jml f:$008006
.endproc

live_tiles: .word $200c,$2009,$2016,$2005

; The classifier calls this once per generated token with A16 and X/Y16.
; Keep its DBR, direct page and stack intact across the scene-bank call.
.proc receive_piece
    .a16
    .i16
    phb
    phk
    plb
    lda f:AIR_COUNT
    cmp #8
    bcs :+
    inc a
    sta f:AIR_COUNT
    dec a
    asl a
    tax
    lda a:$1f48
    sta f:AIR_IDS,x
:
    lda a:$1f48
    asl a
    tax
    lda display_offsets,x
    tay
    lda display_pieces,y
    and #255
    bne :+
    jmp @return
:
    ; X indexes output words. Y walks the length-prefixed token piece.
    clc
    adc f:VOICE_LEN
    cmp #25
    bcc :+
    lda #24
:
    asl a
    pha
    lda f:VOICE_LEN
    asl a
    tax
@letter:
    txa
    cmp 1,s
    beq @complete
    iny
    lda display_pieces,y
    and #255
    ora #$2000
    sta f:VOICE_TEXT,x
    inx
    inx
    bra @letter
@complete:
    pla
    lsr a
    cmp f:VOICE_LEN
    beq @return
    sta f:VOICE_LEN
    lda f:VISIBLE_PIECE
    bne @transfer
    ; Leading spaces stay in the received text but do not replace the tuning hint.
@ink:
    dex
    dex
    lda f:VOICE_TEXT,x
    and #31
    bne @transfer
    cpx #0
    bne @ink
    bra @return
@transfer:
    ; The controller NMI owns the cursor. After a fresh VBlank edge and
    ; auto-read, publish only row 20. SRAM and model scratch stay untouched.
    sep #$20
    .a8
@active:
    lda a:$4212
    bmi @active
@blank:
    lda a:$4212
    bpl @blank
    ; Channel zero belongs to model prefix restores and scene repaints.
    ; Channel one transfers this stable WRAM row to alternating VRAM ports.
    lda #$80
    sta VMAIN
    lda #<VOICE_ROW
    sta a:$4312
    lda #>VOICE_ROW
    sta a:$4313
    lda #^VOICE_ROW
    sta a:$4314
    rep #$20
    .a16
    lda #$1801
    sta a:$4310
    lda #58
    sta a:$4315
    lda #$0682
    sta VMADD
    sep #$20
    .a8
    lda #2
    sta a:$420b
    rep #$20
    .a16
    lda f:VOICE_LEN
    sta f:VISIBLE_PIECE
@return:
    plb
    rtl
.endproc

.proc return_voice
    rep #$30
    .a16
    .i16
    ldx #$01ff
    txs
    phk
    plb
    lda #0
    tcd
    lda #2
    sta f:VOICE
    jmp restore_watch
.endproc

.proc cancel_voice
    rep #$30
    .a16
    .i16
    ldx #$01ff
    txs
    phk
    plb
    lda #0
    tcd
    sta f:VOICE_LEN
    sta f:VISIBLE_PIECE
    ldx #46
@discard:
    sta f:VOICE_TEXT,x
    dex
    dex
    bpl @discard
    lda #3
    sta f:VOICE
.endproc
restore_watch:
    sep #$20
    .a8
    jsr mute_receiver
    lda #1
    sta NMITIMEN
    rep #$30
    .a16
    .i16
    lda #2
    sta a:PAGE
    lda f:$7e3300
    sta a:CLUE
    lda f:$7e3302
    sta a:PICK
    lda f:$7e3205
    and #255
    cmp #2
    bne @pad
    jsr file_night
    lda a:PICK
    clc
    adc #3
    sta a:PAGE
    stz a:PICK
    stz a:ARCHIVE
    lda #0
    sta f:VOICE
@pad:
    lda a:$4218
    sta a:PREV
    jsr repaint
    .a8
@visible:
    lda a:$4212
    bmi @visible
@blank:
    lda a:$4212
    bpl @blank
    lda f:VOICE
    cmp #2
    bne @poll
    lda #1
    sta a:$0010
@poll:
    jmp poll_watch

.proc draw_voice
    .a16
    .i16
    lda a:PAGE
    cmp #2
    beq :+
    rts
:
    lda f:VOICE
    cmp #1
    bne @status
    ldx #21*64+4
    ldy #flash_hint
@hint:
    lda $0000,y
    and #255
    beq @status
    sec
    sbc #64
.ifndef NIGHT_JA
    and #31
.endif
    ora #$2000
    sta a:SHADOW,x
    iny
    inx
    inx
    bra @hint
@status:
    lda f:VOICE
    asl a
    tax
    ldy voice_labels,x
    cpx #4
    bne :+
    lda f:VISIBLE_PIECE
    bne :+
    ldy #no_line
:
    ldx #20*64+4
@label:
    lda $0000,y
    and #255
    beq @text
    sec
    sbc #64
.ifndef NIGHT_JA
    and #31
.endif
    ora #$2000
    sta a:SHADOW,x
    inx
    inx
    iny
    bra @label
@text:
    lda f:VOICE
    cmp #2
    bne @done
    lda f:VISIBLE_PIECE
    beq @done
    ldx #0
@copy:
    txa
    lsr a
    cmp f:VOICE_LEN
    bcs @done
    lda f:VOICE_TEXT,x
    ora #$2000
    sta a:SHADOW+20*64+14,x
    inx
    inx
    bra @copy
@done:
    rts
voice_labels: .word quiet, pending, live, skipped
flash_hint: caption "Y  LOW HIGH LOW HIGH"
quiet: caption "X  HEAR THE RELAY"
pending: caption "RECEIVING  B SKIP"
live: caption "LIVE"
no_line: caption "NO LINE RECEIVED"
skipped: caption "RELAY SKIPPED"
.endproc

; Single BG3 tile displays completed flashes, a lit lamp or a missed beat.
flash_tiles:
    .word 0,0,0,0,0,0,0,0
    .word 0,0,$80,$80,$80,0,0,0
    .word 0,0,$a0,$a0,$a0,0,0,0
    .word 0,0,$a8,$a8,$a8,0,0,0
    .word $10,$54,$38,$7c,$38,$10,$38,0
    .word 0,$44,$28,$10,$28,$44,0,0
