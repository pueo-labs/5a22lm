; One immediate proposal between completed auditions. The fixed event coordinate
; is bar two, beat three. Only rests and the two legal monophonic bass pitches
; can reach the transport. Other slots stay in the read-only score.
EDIT=$70
INTENT=$72
POLICY=$74
OWNER=$76
REVISION=$78
SCORES=$7a
PROPOSALS=$80
SOURCE_PITCH=$82
TARGET_SLOT=$86
.proc cadence_input
    .a16
    lda a:VENUE
    ora a:ACTIVE
    ora a:KEEPER
    beq :+
    lda #0
    rts
:
    lda a:BOOK
    bne :+
    rts
:
    lda a:HEARD
    bne :+
    rts
:
    lda a:TRACE_N
    cmp #16
    bne @ignore
    lda a:TRACE+26
    cmp #4
    bcc @ignore
    cmp #6
    bcs @ignore
    ldx #40
@valid_pickup:
    lda a:TRACE+2,x
    beq @ignore
    cmp #4
    bcs @ignore
    inx
    inx
    inx
    inx
    cpx #48
    bne @valid_pickup
    lda a:PAD
    bit #$4000              ; Y cycles the comparison before an audition
    beq @intent
    inc a:POLICY
    lda a:POLICY
    cmp #3
    bcc @handled
    stz a:POLICY
@handled:
    lda #1
    sta a:DIRTY
    rts
@intent:
    and #$0300
    cmp #$0200
    beq @space
    cmp #$0100
    bne @ignore
    lda #1
    bra @fit
@space:
    lda #0
@fit:
    sta a:INTENT
.ifdef LOCKED_SLOT
    lda #11
.else
    lda #12
.endif
    sta a:TARGET_SLOT
    lda a:TAKE
    sta a:OWNER
    lda a:RUNS
.ifdef STALE_EDIT
    dec a
.endif
    sta a:REVISION
    jsr cadence_choose
.ifdef BAD_BASS
    lda #3
.endif
    jsr cadence_publish
    lda #1
    rts
@ignore:
    lda #0
    rts
.endproc
.proc cadence_choose
    .a16
    lda a:POLICY
    beq @model
    lda a:INTENT
    beq @rest
    lda a:POLICY
    cmp #2
    beq @authored
    lda a:TRACE+46          ; Last pickup pitch against the preceding note.
    cmp a:TRACE+42
    beq @anchor
    bcc @low
    lda #5
    rts
@low:
    lda #4
    rts
@anchor:
    lda a:TRACE+26
    rts
@authored:
    lda a:SOURCE_PITCH
    rts
@rest:
    lda #0
    rts
@model:
    stz a:SCORES
    stz a:SCORES+2
    stz a:SCORES+4
    lda #0
    jsr cadence_feature
    lda a:INTENT
    inc a
    jsr cadence_feature
    lda a:TRACE+46
    cmp a:TRACE+42
    beq @level
    bcc @down
    lda #5
    bra @contour
@level:
    lda #4
    bra @contour
@down:
    lda #3
@contour:
    jsr cadence_feature
    lda a:TRACE+42
    clc
    adc #5
    jsr cadence_feature
    lda a:TRACE+46
    clc
    adc #8
    jsr cadence_feature
    lda a:TRACE+26
    clc
    adc #8
    jsr cadence_feature
    ldx #0
    ldy #2
@rank:
    lda a:SCORES,y
    sec
    sbc a:SCORES,x         ; Six bounded trained word weights, no overflow.
    bmi @next
    beq @next
    tyx
@next:
    iny
    iny
    cpy #6
    bne @rank
    lda classes,x
    rts
.endproc
.proc cadence_feature
    .a16
    ; Row has three signed 16-bit class contributions.
    asl
    sta a:$84
    asl
    clc
    adc a:$84
    tax
    ldy #0
@add:
    lda weights,x
    clc
    adc a:SCORES,y
    sta a:SCORES,y
    inx
    inx
    iny
    iny
    cpy #6
    bne @add
    rts
.endproc
.proc cadence_publish
    .a16
    ldx a:TARGET_SLOT
    cpx #12
    bne @reject
    ldx a:OWNER
    cpx a:TAKE
    bne @reject
    ldx a:REVISION
    cpx a:RUNS
    bne @reject
    ldx a:ACTIVE
    bne @reject
    cmp #0
    beq @accept
    cmp #4
    beq @accept
    cmp #5
    bne @reject
@accept:
    sta a:EDIT
    inc a:PROPOSALS
    jsr begin
@reject:
    rts
.endproc
classes: .word 0,4,5
model_name: .asciiz "FITTED   Y COMPARE"
rule_name: .asciiz "CONTOUR RULE   Y COMPARE"
hand_name: .asciiz "AUTHORED   Y COMPARE"
edit_keys: .asciiz "LEFT SPACE   RIGHT ANSWER"
wrote_rest: .asciiz "LEFT THE ENDING OPEN"
wrote_g: .asciiz "BASS ANSWERS ON G"
wrote_a: .asciiz "BASS ANSWERS ON A"
.byte "MEASURE-CADENCE-V1",0
weights: .res 14*3*2
