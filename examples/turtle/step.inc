    lda a:POS
    cmp #41
    bcc @fork
    cmp #215
    bcc @horizontal
@fork:
    lda a:LAST_PAD
    and #$0c00
    cmp #$0800
    beq @upper
    cmp #$0400
    bne @horizontal
    lda #1
    bra @route
@upper:
    lda #0
@route:
    sta a:ROUTE
@horizontal:
    lda a:COOLDOWN
    beq @move
    dec a:COOLDOWN
    bra @body
@move:
    lda a:LAST_PAD
    and #$0300
    cmp #$0200
    beq @left
    cmp #$0100
    bne @body
    stz a:FACE
    lda a:POS
    cmp #232
    bcs @body
    inc a
    inc a
    bra @step
@left:
    lda #$40
    sta a:FACE
    lda a:POS
    cmp #24
    bcc @body
    beq @body
    dec a
    dec a
@step:
    sta a:POS
    cmp #54
    bcc :+
    cmp #200
    bcs :+
    lda a:ROUTE
    sta a:ARRIVAL
:
    inc a:STEPS
    lda #1
    sta a:COOLDOWN
