; Persistent radio state lives outside the model's layer scratch.
; 0 idle, 1 waiting, 2 live fragment ready, 3 cancelled.
VOICE = $7e3304
VOICE_LEN = $7e3306
VOICE_TEXT = $7e3340
CUE_EPOCH = $7e33c0
ARCHIVE_MODE = $7e33c2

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
    jsr repaint
    sep #$20
    .a8
    jsr tune_receiver
    jml f:$008006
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
    sep #$20
    .a8
    lda #1
    sta NMITIMEN
    rep #$20
    .a16
    lda a:$1f4e
    dec a
    asl a
    sta a:$70
@piece:
    ldx a:$70
    lda a:$1f50,x
    asl a
    tax
    lda display_offsets,x
    tay
    lda display_pieces,y
    and #255
    sta a:$72
@letter:
    lda a:$72
    beq @next
    iny
    lda f:VOICE_LEN
    cmp #24
    bcs @ready
    asl a
    tax
    lda display_pieces,y
    and #255
    cmp #27
    bne @put
    inc a
@put:
    sta f:VOICE_TEXT,x
    lda f:VOICE_LEN
    inc a
    sta f:VOICE_LEN
    dec a:$72
    bra @letter
@next:
    inc a:$70
    inc a:$70
    lda a:$1f46
    asl a
    cmp a:$70
    bne @piece
@ready:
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
    bne @done
    lda f:VOICE
    asl a
    tax
    ldy voice_labels,x
    ldx #20*64+4
@label:
    lda $0000,y
    and #255
    beq @text
    sec
    sbc #64
    and #31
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
quiet: .byte "X  HEAR THE RELAY",0
pending: .byte "RECEIVING  B SKIP",0
live: .byte "LIVE",0
skipped: .byte "RELAY SKIPPED",0
.endproc
