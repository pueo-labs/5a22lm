; Six-position offline diagnostic. One immutable checkpoint after position 3.
; SRAM: commit word, identity (32), four input IDs and pending ID (10),
; next sampler state (2), CRC16 (2). Only 48 bytes are used.
SAVE = $700000
SAVE_IDENTITY = $0e8000
SAVE_ROUTE = $7e3700
SAVE_INPUTS = $7e3702
SAVE_STATES = $7e3710
SAVE_CRC = $7e3720

.proc saved_crc
    .a16
    .i16
    lda a:SEQ_CRC
    sta f:SAVE_CRC
    lda #$ffff
    sta a:SEQ_CRC
    ldx #2
@byte:
    lda f:SAVE,x
    jsr sequence_crc_byte
    inx
    cpx #46
    bne @byte
    lda a:SEQ_CRC
    pha
    lda f:SAVE_CRC
    sta a:SEQ_CRC
    pla
    rts
.endproc

.if ::FIRST_LAYER = 0
.proc saved_boot
    .a16
    .i16
    lda #$ace1
    sta f:PULSE_STATE
    lda #0
    sta f:SAVE_ROUTE
    sta f:$7e3722
    lda f:SAVE
    cmp #$c156
    bne @fresh
    jsr saved_crc
    cmp f:SAVE+46
    bne @fresh
    ldx #0
@identity:
    lda f:SAVE+2,x
    cmp f:SAVE_IDENTITY,x
    bne @fresh
    inx
    inx
    cpx #32
    bne @identity
    ldx #0
    ldy a:seq_prompt_len
@prompt:
    lda f:SAVE+34,x
    cmp a:seq_prompt_ids,x
    bne @fresh
    inx
    inx
    dey
    bne @prompt
    ldx #0
@id:
    lda f:SAVE+34,x
    cmp #512
    bcs @fresh
    inx
    inx
    cpx #10
    bne @id
    lda f:SAVE+44
    beq @fresh
    ; Valid battery waits for Start to restore or B to discard the request.
    sep #$20
    .a8
    lda #1
    sta a:$4200
    rep #$20
    .a16
@pad:
    lda a:$4218
    bit #$8000
    bne @cancel
    bit #$1000
    beq @pad
    lda #1
    sta f:SAVE_ROUTE
    lda f:SAVE+44
    sta f:PULSE_STATE
    rts
@cancel:
    lda #2
    sta f:SAVE_ROUTE
@fresh:
    rts
.endproc

.proc saved_input
    .a16
    .i16
    lda a:SEQ_POS
    asl a
    tax
    cmp #10
    bcs @record
    lda f:SAVE_ROUTE
    cmp #1
    bne @record
    lda f:SAVE+34,x
    sta a:SEQ_TOKEN
@record:
    lda a:SEQ_TOKEN
    sta f:SAVE_INPUTS,x
    rts
.endproc
.endif

.if ::FIRST_LAYER = 4
.proc saved_sample
    .a16
    .i16
    lda a:SEQ_POS
    inc a
    cmp a:SEQ_PREFIX_LEN
    bcc @record
    lda f:SAVE_ROUTE
    cmp #1
    bne @draw
    lda a:SEQ_POS
    cmp #4
    bcs @draw
    ; At an already sampled position use the recorded next input.
    asl a
    tax
    lda f:SAVE+36,x
    sta a:$1c00
    bra @record
@draw:
    jsr radio_sample
@record:
    lda a:SEQ_POS
    asl a
    tax
    lda f:PULSE_STATE
    sta f:SAVE_STATES,x
    rts
.endproc

.proc saved_checkpoint
    .a16
    .i16
    lda a:SEQ_POS
    cmp #4
    bne @done
    lda f:SAVE_ROUTE
    bne @done
    lda #0
    sta f:SAVE
    ldx #0
@identity:
    lda f:SAVE_IDENTITY,x
    sta f:SAVE+2,x
    inx
    inx
    cpx #32
    bne @identity
    ldx #0
@ids:
    lda f:SAVE_INPUTS,x
    sta f:SAVE+34,x
    inx
    inx
    cpx #8
    bne @ids
    lda a:SEQ_TOKEN
    sta f:SAVE+42
    lda f:PULSE_STATE
    sta f:SAVE+44
    jsr saved_crc
    sta f:SAVE+46
    lda #$c156
    sta f:SAVE
    lda #$ca
    sta f:$7e3722
@done:
    rts
.endproc
.endif
